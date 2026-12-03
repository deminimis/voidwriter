use super::{snapshots::PortableSnapshot, *};
use std::collections::{HashMap, HashSet};

pub const MAX_BACKUP_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: Uuid,
    pub title: String,
    pub chapters: Vec<Uuid>,
}

#[derive(Default)]
pub(super) struct Projects {
    records: HashMap<Uuid, Project>,
    owners: HashMap<Uuid, Uuid>,
}

impl Projects {
    pub(super) fn open(root: &Path) -> io::Result<Self> {
        let base = root.join("projects");
        fs::create_dir_all(&base)?;
        let mut projects = Self::default();
        for (id, path) in id_dirs(&base)? {
            let mut project: Project = read_json(&path.join("project.json"))?;
            project.id = id;
            let mut discovered = Vec::new();
            for collection in ["chapters", "trash"] {
                for (chapter_id, _) in id_dirs(&path.join(collection))? {
                    if projects.owners.insert(chapter_id, id).is_some() {
                        return Err(invalid("A chapter appears in more than one folder."));
                    }
                    discovered.push(chapter_id);
                }
            }
            let mut seen = HashSet::new();
            project
                .chapters
                .retain(|chapter| projects.owner(*chapter) == Some(id) && seen.insert(*chapter));
            discovered.sort_unstable();
            project.chapters.extend(
                discovered
                    .into_iter()
                    .filter(|chapter| seen.insert(*chapter)),
            );
            projects.records.insert(id, project);
        }
        Ok(projects)
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.records.keys().copied()
    }

    pub(super) fn owner(&self, id: Uuid) -> Option<Uuid> {
        self.owners.get(&id).copied()
    }

    fn project(&self, id: Uuid) -> io::Result<Project> {
        let mut project = self
            .records
            .get(&id)
            .cloned()
            .ok_or_else(|| invalid("Project not found."))?;
        project
            .chapters
            .retain(|chapter| self.owner(*chapter) == Some(id));
        Ok(project)
    }

    pub(super) fn prepare_attach(
        &self,
        root: &Path,
        id: Uuid,
        project_id: Option<Uuid>,
    ) -> io::Result<Option<Project>> {
        project_id
            .map(|project_id| {
                let mut project = self.project(project_id)?;
                project.chapters.push(id);
                // The chapter directory is authoritative if the move fails.
                write_json(
                    &project_dir(root, project_id).join("project.json"),
                    &project,
                )?;
                Ok(project)
            })
            .transpose()
    }

    pub(super) fn attached(&mut self, id: Uuid, project: Option<Project>) {
        if let Some(project) = project {
            self.owners.insert(id, project.id);
            self.records.insert(project.id, project);
        } else {
            self.owners.remove(&id);
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableProject {
    version: u32,
    pub title: String,
    chapters: Vec<PortableChapter>,
}

#[derive(Deserialize, Serialize)]
struct PortableChapter {
    title: String,
    format: Format,
    text: String,
    cursor: Cursor,
    starred: bool,
    archived: bool,
    snapshots: Vec<PortableSnapshot>,
}

pub struct ChapterExport {
    pub title: String,
    pub text: String,
}

pub(super) fn project_dir(root: &Path, id: Uuid) -> PathBuf {
    root.join("projects").join(id.to_string())
}

impl Store {
    pub fn projects(&self) -> Vec<Project> {
        let mut projects: Vec<_> = self
            .projects
            .ids()
            .filter_map(|id| self.projects.project(id).ok())
            .collect();
        projects.sort_unstable_by(|a, b| a.title.cmp(&b.title).then(a.id.cmp(&b.id)));
        projects
    }

    pub fn create_project(&mut self, title: String) -> io::Result<Project> {
        self.install_project(PortableProject {
            title,
            version: 1,
            chapters: Vec::new(),
        })
    }

    pub fn restore_project_backup(&mut self, mut backup: PortableProject) -> io::Result<Project> {
        let title = validate_title(&backup.title)?;
        let occupied: HashSet<_> = self
            .projects
            .records
            .values()
            .map(|project| project.title.as_str())
            .collect();
        let mut name = title.clone();
        let mut number = 2;
        while occupied.contains(name.as_str()) {
            let suffix = format!(" ({number})");
            let stem: String = title.chars().take(120 - suffix.len()).collect();
            name = format!("{}{suffix}", stem.trim_end());
            number += 1;
        }
        backup.title = name;
        self.install_project(backup)
    }

    pub fn rename_project(&mut self, id: Uuid, title: &str) -> io::Result<Project> {
        let mut project = self.projects.project(id)?;
        project.title = validate_title(title)?;
        self.save_project(project)
    }

    pub fn move_chapter(&mut self, id: Uuid, target: Option<Uuid>) -> io::Result<Summary> {
        let from = self.document_dir(id, false);
        let metadata = read_json(&from.join("meta.json"))?;
        let result = summary(id, false, &from, metadata, target)?;
        if self.projects.owner(id) == target {
            return Ok(result);
        }

        let base = self.project_collection(target, false)?;
        let to = base.join(id.to_string());
        if to.try_exists()? {
            return Err(invalid(
                "That folder already contains a draft with the same ID.",
            ));
        }
        let order = self.projects.prepare_attach(&self.root, id, target)?;
        fs::rename(&from, &to)?;
        self.projects.attached(id, order);
        sync_directory(from.parent().expect("collection path"));
        sync_directory(&base);
        Ok(result)
    }

    pub fn reorder_chapter(&mut self, project_id: Uuid, id: Uuid, step: i8) -> io::Result<Project> {
        if ![-1, 1].contains(&step) {
            return Err(invalid("Choose a direction to move the chapter."));
        }
        let mut project = self.projects.project(project_id)?;
        let ordered: Vec<_> = project
            .chapters
            .iter()
            .enumerate()
            .filter(|(_, id)| self.document_dir(**id, false).is_dir())
            .collect();
        let index = ordered
            .iter()
            .position(|(_, chapter)| **chapter == id)
            .ok_or_else(|| invalid("Chapter not found in this project."))?;
        let Some(next) = index
            .checked_add_signed(isize::from(step))
            .and_then(|i| ordered.get(i))
        else {
            return Ok(project);
        };
        let from = ordered[index].0;
        let to = next.0;
        project.chapters.swap(from, to);
        self.save_project(project)
    }

    pub fn project_export(&self, id: Uuid) -> io::Result<(String, Vec<ChapterExport>)> {
        let project = self.projects.project(id)?;
        let mut chapters = Vec::new();
        let mut bytes = 0;
        for id in project.chapters {
            if !self.document_dir(id, false).is_dir() {
                continue;
            }
            let doc = self.read_document(id)?;
            add_bytes(&mut bytes, doc.text.len())?;
            chapters.push(ChapterExport {
                title: doc.summary.title,
                text: doc.text,
            });
        }
        if chapters.is_empty() {
            return Err(invalid("This project has no chapters to export."));
        }
        Ok((project.title, chapters))
    }

    pub fn portable_project(&self, id: Uuid) -> io::Result<PortableProject> {
        let project = self.projects.project(id)?;
        let mut chapters = Vec::new();
        let mut bytes = 0;
        for id in project.chapters {
            let archived = self.document_dir(id, true).is_dir();
            let dir = self.document_dir(id, archived);
            let metadata: Metadata = read_json(&dir.join("meta.json"))?;
            let text = read_text(&body_path(&dir, metadata.format))?;
            add_bytes(&mut bytes, text.len())?;
            let mut history = Vec::new();
            for info in snapshots::list(&dir)? {
                let text = snapshots::read_snapshot(&dir, info.id)?;
                add_bytes(&mut bytes, text.len())?;
                history.push(PortableSnapshot { info, text });
            }
            chapters.push(PortableChapter {
                text,
                archived,
                title: metadata.title,
                format: metadata.format,
                cursor: metadata.cursor,
                starred: metadata.starred,
                snapshots: history,
            });
        }
        Ok(PortableProject {
            version: 1,
            title: project.title,
            chapters,
        })
    }

    pub fn install_project(&mut self, backup: PortableProject) -> io::Result<Project> {
        if backup.version != 1 {
            return Err(invalid(
                "This version of the project backup is unsupported.",
            ));
        }
        let id = Uuid::new_v4();
        let title = validate_title(&backup.title)?;
        let base = self.root.join("projects");
        let stage = tempfile::Builder::new()
            .prefix(".incoming-")
            .tempdir_in(&base)?;
        for folder in ["chapters", "trash"] {
            fs::create_dir(stage.path().join(folder))?;
        }
        let mut chapters = Vec::with_capacity(backup.chapters.len());
        for chapter in backup.chapters {
            let id = Uuid::new_v4();
            let dir = stage
                .path()
                .join(if chapter.archived {
                    "trash"
                } else {
                    "chapters"
                })
                .join(id.to_string());
            let metadata = Metadata {
                title: validate_title(&chapter.title)?,
                format: chapter.format,
                cursor: chapter.cursor,
                starred: chapter.starred,
                checkpoint_at: now_ms(),
            };
            validate_text(&chapter.text)?;
            validate_cursor(chapter.cursor)?;
            fs::create_dir(&dir)?;
            write_json(&dir.join("meta.json"), &metadata)?;
            write_atomic(&body_path(&dir, chapter.format), chapter.text.as_bytes())?;
            for snapshot in chapter.snapshots {
                let info = snapshots::SnapshotInfo {
                    id: Uuid::new_v4(),
                    ..snapshot.info
                };
                snapshots::write_snapshot(&dir, &info, &snapshot.text)?;
            }
            sync_directory(dir.parent().expect("collection path"));
            chapters.push(id);
        }
        let project = Project {
            id,
            title,
            chapters,
        };
        write_json(&stage.path().join("project.json"), &project)?;
        fs::rename(stage.path(), project_dir(&self.root, id))?;
        sync_directory(&base);
        self.projects
            .owners
            .extend(project.chapters.iter().map(|chapter| (*chapter, id)));
        self.projects.records.insert(id, project.clone());
        Ok(project)
    }

    pub(super) fn project_collection(
        &self,
        project_id: Option<Uuid>,
        archived: bool,
    ) -> io::Result<PathBuf> {
        let Some(id) = project_id else {
            return Ok(self.collection(archived));
        };
        if !self.projects.records.contains_key(&id) {
            return Err(invalid("Project not found."));
        }
        Ok(project_dir(&self.root, id).join(if archived { "trash" } else { "chapters" }))
    }

    fn save_project(&mut self, project: Project) -> io::Result<Project> {
        write_json(
            &project_dir(&self.root, project.id).join("project.json"),
            &project,
        )?;
        self.projects.records.insert(project.id, project.clone());
        Ok(project)
    }
}

fn add_bytes(total: &mut u64, additional: usize) -> io::Result<()> {
    *total += additional as u64;
    if *total > MAX_BACKUP_BYTES {
        return Err(invalid("This project exceeds the 128 MiB export limit."));
    }
    Ok(())
}
