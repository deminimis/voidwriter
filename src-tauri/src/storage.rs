use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[cfg(test)]
mod project_tests;
mod projects;
mod search;
mod snapshots;
pub use projects::{ChapterExport, PortableProject, Project, MAX_BACKUP_BYTES};
pub use search::{search_manuscript, SearchHit};
pub use snapshots::SnapshotInfo;

pub const MAX_TEXT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Markdown,
    Text,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Text => "txt",
        }
    }

    pub fn accepts(self, path: &Path) -> bool {
        let extension = path.extension().and_then(|value| value.to_str());
        extension.is_some_and(|value| {
            value.eq_ignore_ascii_case(self.extension())
                || matches!(self, Self::Markdown) && value.eq_ignore_ascii_case("markdown")
        })
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cursor {
    pub start: usize,
    pub end: usize,
    pub scroll_top: Option<u32>,
    pub formatted: Option<FormattedCursor>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormattedCursor {
    pub start: usize,
    pub end: usize,
    pub scroll_top: u32,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum ContextMode {
    Show,
    Dim,
    #[default]
    Hide,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Theme {
    #[default]
    System,
    Light,
    Paper,
    Dark,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Font {
    #[default]
    Serif,
    Sans,
    Mono,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    theme: Theme,
    font: Font,
    font_size: u32,
    title_font_size: u32,
    line_height: f32,
    editor_width: u32,
    typing_guide: u32,
    show_title: bool,
    show_status_bar: bool,
    spellcheck: bool,
    timer_minutes: u32,
    word_goal: u32,
    sidebar: bool,
    focus: bool,
    typewriter: bool,
    typewriter_upper: bool,
    focus_lines: u32,
    paragraph_focus: bool,
    context_mode: ContextMode,
    formatted_markdown: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            font: Font::Serif,
            font_size: 21,
            title_font_size: 52,
            line_height: 1.75,
            editor_width: 690,
            typing_guide: 0,
            show_title: true,
            show_status_bar: true,
            spellcheck: true,
            timer_minutes: 25,
            word_goal: 500,
            sidebar: true,
            focus: false,
            typewriter: false,
            typewriter_upper: false,
            focus_lines: 0,
            paragraph_focus: false,
            context_mode: ContextMode::Hide,
            formatted_markdown: false,
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Session {
    preferences: Preferences,
    recent: Vec<Uuid>,
}

#[derive(Deserialize, Serialize)]
struct Metadata {
    title: String,
    format: Format,
    #[serde(default)]
    starred: bool,
    #[serde(default)]
    cursor: Cursor,
    #[serde(default)]
    checkpoint_at: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: Uuid,
    pub title: String,
    pub format: Format,
    pub starred: bool,
    pub archived: bool,
    pub modified: u64,
    pub project_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct Document {
    pub summary: Summary,
    pub text: String,
    pub cursor: Cursor,
}

#[derive(Serialize)]
pub struct Workspace {
    documents: Vec<Summary>,
    active: Option<Document>,
    preferences: Preferences,
    recent: Vec<Uuid>,
    projects: Vec<Project>,
}

pub struct Store {
    root: PathBuf,
    session: Session,
    projects: projects::Projects,
    _lock: File,
}

impl Store {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("library.lock"))?;
        lock.try_lock()
            .map_err(|error| io::Error::other(format!("Could not lock the library: {error}")))?;
        fs::create_dir_all(root.join("documents"))?;
        fs::create_dir_all(root.join("trash"))?;
        let projects = projects::Projects::open(&root)?;
        let session = match read_json(&root.join("settings.json")) {
            Ok(session) => session,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Session::default(),
            Err(error) => return Err(error),
        };
        Ok(Self {
            root,
            session,
            projects,
            _lock: lock,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn workspace(&mut self) -> io::Result<Workspace> {
        let mut documents = self.list()?;
        let active = self
            .session
            .recent
            .iter()
            .find(|id| documents.iter().any(|doc| !doc.archived && doc.id == **id))
            .copied()
            .or_else(|| documents.iter().find(|doc| !doc.archived).map(|doc| doc.id));
        let active = match active {
            Some(id) => Some(self.read_document(id)?),
            None if documents.is_empty() && !self.root.join("settings.json").is_file() => {
                let doc = self.create_document("Untitled", Format::Markdown, String::new())?;
                documents = self.list()?;
                Some(doc)
            }
            None => None,
        };
        Ok(Workspace {
            documents,
            active,
            preferences: self.session.preferences,
            recent: self.session.recent.clone(),
            projects: self.projects(),
        })
    }

    pub fn select_document(&mut self, id: Uuid) -> io::Result<Document> {
        let doc = self.read_document(id)?;
        self.mark_recent(id);
        Ok(doc)
    }

    pub fn read_document(&self, id: Uuid) -> io::Result<Document> {
        let dir = self.document_dir(id, false);
        let metadata: Metadata = read_json(&dir.join("meta.json"))?;
        let text = read_text(&body_path(&dir, metadata.format))?;
        let cursor = metadata.cursor;
        let summary = summary(id, false, &dir, metadata, self.projects.owner(id))?;
        Ok(Document {
            summary,
            text,
            cursor,
        })
    }

    pub fn create_document(
        &mut self,
        title: &str,
        format: Format,
        text: String,
    ) -> io::Result<Document> {
        self.create_draft(title, format, text, None)
    }

    pub fn create_draft(
        &mut self,
        title: &str,
        format: Format,
        text: String,
        project_id: Option<Uuid>,
    ) -> io::Result<Document> {
        validate_text(&text)?;
        let title = validate_title(title)?;
        let id = Uuid::new_v4();
        let base = self.project_collection(project_id, false)?;
        let stage = tempfile::Builder::new()
            .prefix(".incoming-")
            .tempdir_in(&base)?;
        let cursor = Cursor::default();
        let metadata = Metadata {
            title,
            format,
            starred: false,
            cursor,
            checkpoint_at: 0,
        };
        write_atomic(&body_path(stage.path(), format), text.as_bytes())?;
        write_json(&stage.path().join("meta.json"), &metadata)?;
        let dir = base.join(id.to_string());
        let order = self.projects.prepare_attach(&self.root, id, project_id)?;
        fs::rename(stage.path(), &dir)?;
        sync_directory(&base);
        self.projects.attached(id, order);
        self.mark_recent(id);
        Ok(Document {
            summary: summary(id, false, &dir, metadata, project_id)?,
            text,
            cursor,
        })
    }

    pub fn duplicate_document(&mut self, id: Uuid) -> io::Result<Document> {
        let doc = self.read_document(id)?;
        let title: String = doc.summary.title.chars().take(115).collect();
        self.create_draft(
            &format!("{title} copy"),
            doc.summary.format,
            doc.text,
            doc.summary.project_id,
        )
    }

    pub fn save_document(&self, id: Uuid, text: Option<String>, cursor: Cursor) -> io::Result<u64> {
        validate_cursor(cursor)?;
        let path = self.document_dir(id, false);
        let metadata_path = path.join("meta.json");
        let mut metadata: Metadata = read_json(&metadata_path)?;
        let body = body_path(&path, metadata.format);
        let mut metadata_changed = false;
        if let Some(text) = text {
            validate_text(&text)?;
            let now = now_ms();
            if now.saturating_sub(metadata.checkpoint_at) >= snapshots::AUTOMATIC_INTERVAL {
                if let Err(error) = snapshots::checkpoint_previous(&path, &body, &text) {
                    eprintln!("Could not make an automatic checkpoint: {error}");
                }
                metadata.checkpoint_at = now;
                metadata_changed = true;
            }
            write_atomic(&body, text.as_bytes())?;
        }
        if metadata.cursor != cursor {
            metadata.cursor = cursor;
            metadata_changed = true;
        }
        if metadata_changed {
            write_json(&metadata_path, &metadata)?;
        }
        modified(&body)
    }

    pub fn rename_document(&self, id: Uuid, title: &str) -> io::Result<Summary> {
        let title = validate_title(title)?;
        self.update_metadata(id, |metadata| metadata.title = title)
    }

    pub fn star_document(&self, id: Uuid, starred: bool) -> io::Result<Summary> {
        self.update_metadata(id, |metadata| metadata.starred = starred)
    }

    pub fn archive_document(&self, id: Uuid, archived: bool) -> io::Result<Summary> {
        let from = self.document_dir(id, !archived);
        let to = self.document_dir(id, archived);
        let metadata = read_json(&from.join("meta.json"))?;
        let result = summary(id, archived, &from, metadata, self.projects.owner(id))?;
        fs::rename(from, to)?;
        sync_directory(
            self.document_dir(id, false)
                .parent()
                .expect("collection path"),
        );
        sync_directory(
            self.document_dir(id, true)
                .parent()
                .expect("collection path"),
        );
        Ok(result)
    }

    pub fn save_preferences(&mut self, preferences: Preferences) -> io::Result<()> {
        if !(12..=48).contains(&preferences.font_size)
            || !(18..=72).contains(&preferences.title_font_size)
            || !(1.2..=2.2).contains(&preferences.line_height)
            || !(280..=1440).contains(&preferences.editor_width)
            || preferences.focus_lines > 40
            || preferences.typing_guide > 3
            || !(1..=120).contains(&preferences.timer_minutes)
            || !(1..=100_000).contains(&preferences.word_goal)
        {
            return Err(invalid("An editor preference is out of range."));
        }
        let session = Session {
            preferences,
            ..self.session.clone()
        };
        self.save_session(session)
    }

    fn mark_recent(&mut self, id: Uuid) {
        if self.session.recent.first() == Some(&id) {
            return;
        }
        let mut session = self.session.clone();
        session.recent.retain(|previous| *previous != id);
        session.recent.insert(0, id);
        session.recent.truncate(30);
        if let Err(error) = self.save_session(session) {
            eprintln!("Could not remember the last opened document: {error}");
        }
    }

    fn save_session(&mut self, session: Session) -> io::Result<()> {
        write_json(&self.root.join("settings.json"), &session)?;
        self.session = session;
        Ok(())
    }

    fn collection(&self, archived: bool) -> PathBuf {
        self.root.join(if archived { "trash" } else { "documents" })
    }

    fn document_dir(&self, id: Uuid, archived: bool) -> PathBuf {
        self.projects
            .owner(id)
            .map_or_else(
                || self.collection(archived),
                |project_id| {
                    projects::project_dir(&self.root, project_id).join(if archived {
                        "trash"
                    } else {
                        "chapters"
                    })
                },
            )
            .join(id.to_string())
    }

    fn list(&self) -> io::Result<Vec<Summary>> {
        let mut documents = Vec::new();
        for archived in [false, true] {
            for project_id in std::iter::once(None).chain(self.projects.ids().map(Some)) {
                for (id, path) in id_dirs(&self.project_collection(project_id, archived)?)? {
                    let metadata = read_json(&path.join("meta.json"))?;
                    documents.push(summary(id, archived, &path, metadata, project_id)?);
                }
            }
        }
        documents.sort_unstable_by(|a, b| b.modified.cmp(&a.modified).then(a.id.cmp(&b.id)));
        Ok(documents)
    }

    fn update_metadata(&self, id: Uuid, update: impl FnOnce(&mut Metadata)) -> io::Result<Summary> {
        let dir = self.document_dir(id, false);
        let path = dir.join("meta.json");
        let mut metadata = read_json(&path)?;
        update(&mut metadata);
        write_json(&path, &metadata)?;
        summary(id, false, &dir, metadata, self.projects.owner(id))
    }
}

fn summary(
    id: Uuid,
    archived: bool,
    dir: &Path,
    metadata: Metadata,
    project_id: Option<Uuid>,
) -> io::Result<Summary> {
    let modified = modified(&body_path(dir, metadata.format))?;
    Ok(Summary {
        id,
        archived,
        title: metadata.title,
        format: metadata.format,
        starred: metadata.starred,
        modified,
        project_id,
    })
}

fn modified(path: &Path) -> io::Result<u64> {
    Ok(epoch_ms(
        fs::metadata(path)?.modified().unwrap_or(UNIX_EPOCH),
    ))
}

fn epoch_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn now_ms() -> u64 {
    epoch_ms(SystemTime::now())
}

fn id_dirs(path: &Path) -> io::Result<Vec<(Uuid, PathBuf)>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if let Some(id) = entry
            .file_name()
            .to_str()
            .and_then(|name| Uuid::parse_str(name).ok())
        {
            if entry.file_type()?.is_dir() {
                dirs.push((id, entry.path()));
            }
        }
    }
    Ok(dirs)
}

fn validate_cursor(cursor: Cursor) -> io::Result<()> {
    if cursor.start > cursor.end
        || cursor.end > MAX_TEXT_BYTES
        || cursor.scroll_top.is_some_and(|top| top > 200_000_000)
        || cursor.formatted.is_some_and(|view| {
            view.start > view.end || view.end > 4 * MAX_TEXT_BYTES || view.scroll_top > 200_000_000
        })
    {
        return Err(invalid("The selection is outside the document."));
    }
    Ok(())
}

fn body_path(dir: &Path, format: Format) -> PathBuf {
    dir.join(format!("draft.{}", format.extension()))
}

fn validate_title(title: &str) -> io::Result<String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        return Err(invalid(
            "Use a title between 1 and 120 characters without line breaks.",
        ));
    }
    Ok(title.to_owned())
}

fn validate_text(text: &str) -> io::Result<()> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(invalid("Documents can be up to 4 MiB of UTF-8 text."));
    }
    if text.contains('\0') {
        return Err(invalid("The document contains null characters."));
    }
    Ok(())
}

pub fn read_text(path: &Path) -> io::Result<String> {
    if !fs::metadata(path)?.is_file() {
        return Err(invalid("Choose a regular text file."));
    }
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_TEXT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let text = String::from_utf8(bytes).map_err(|_| invalid("Choose a UTF-8 text file."))?;
    validate_text(&text)?;
    Ok(text)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    serde_json::from_reader(io::BufReader::new(File::open(path)?)).map_err(io::Error::other)
}

fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_stream_atomic(path, |file| file.write_all(bytes))
}

pub fn write_stream_atomic(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| invalid("The file has no parent folder."))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    write(temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    sync_directory(parent);
    Ok(())
}

#[cfg(unix)]
fn sync_directory(path: &Path) {
    let _ = File::open(path).and_then(|directory| directory.sync_all());
}

#[cfg(not(unix))]
fn sync_directory(_: &Path) {}

pub fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_preferences_keep_saved_values_and_default_new_appearance_options() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        fs::write(
            temp.path().join("settings.json"),
            r#"{"preferences":{"theme":"dark","fontSize":24,"typewriter":true}}"#,
        )?;
        let store = Store::open(temp.path().to_path_buf())?;
        let preferences = store.session.preferences;

        assert!(matches!(preferences.theme, Theme::Dark));
        assert_eq!(preferences.font_size, 24);
        assert!(preferences.typewriter);
        assert_eq!(preferences.typing_guide, 0);
        assert_eq!(preferences.title_font_size, 52);
        assert_eq!(preferences.timer_minutes, 25);
        assert!(preferences.spellcheck);
        assert!(preferences.show_title);
        assert!(preferences.show_status_bar);
        Ok(())
    }

    #[test]
    fn reopens_written_text_and_cursor_and_can_restore_an_archived_draft() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let mut store = Store::open(temp.path().to_path_buf())?;
        let id = store.workspace()?.active.unwrap().summary.id;
        let cursor = Cursor {
            start: 4,
            end: 6,
            scroll_top: Some(120),
            ..Cursor::default()
        };
        let text = "# A scene\n\nThe room was quiet.\n";

        store.save_document(id, Some(text.to_owned()), cursor)?;
        store.rename_document(id, "A scene")?;
        store.star_document(id, true)?;
        store.save_preferences(Preferences {
            typewriter: true,
            ..Preferences::default()
        })?;
        assert!(Store::open(temp.path().to_path_buf()).is_err());
        drop(store);

        let mut store = Store::open(temp.path().to_path_buf())?;
        let workspace = store.workspace()?;
        let draft = workspace.active.unwrap();
        assert_eq!(workspace.recent, vec![id]);
        assert!(workspace.preferences.typewriter);
        assert_eq!(draft.summary.id, id);
        assert_eq!(draft.summary.title, "A scene");
        assert!(draft.summary.starred);
        assert_eq!(draft.text, text);
        assert_eq!((draft.cursor.start, draft.cursor.end), (4, 6));
        assert_eq!(draft.cursor.scroll_top, Some(120));

        assert!(store.archive_document(id, true)?.archived);
        assert!(store.workspace()?.active.is_none());
        assert!(!store.archive_document(id, false)?.archived);
        assert_eq!(store.select_document(id)?.text, text);
        Ok(())
    }

    #[test]
    fn rejected_edit_preserves_the_last_saved_draft() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let mut store = Store::open(temp.path().to_path_buf())?;
        let draft = store.create_document("A draft", Format::Text, "Kept".into())?;
        let id = draft.summary.id;
        let result = store.save_document(id, Some("Invalid\0draft".into()), Cursor::default());
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(store.read_document(id)?.text, "Kept");
        Ok(())
    }
}
