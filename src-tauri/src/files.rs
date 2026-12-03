use crate::{
    commands::{on_worker, Library},
    storage::{
        invalid, read_text, write_atomic, write_stream_atomic, ChapterExport, Document, Format,
        PortableProject, Project, MAX_BACKUP_BYTES,
    },
};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Markdown,
    Text,
}

impl ExportFormat {
    fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Markdown => ("Markdown", &["md", "markdown"]),
            Self::Text => ("Plain text", &["txt"]),
        }
    }
}

#[tauri::command]
pub async fn import_document(
    app: AppHandle,
    window: WebviewWindow,
    library: State<'_, Library>,
    project_id: Option<Uuid>,
) -> Result<Option<Document>, String> {
    let selection = on_worker(move || {
        Ok(app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Import a document")
            .add_filter("Markdown and text", &["md", "markdown", "txt"])
            .blocking_pick_file())
    })
    .await?;
    let Some(selection) = selection else {
        return Ok(None);
    };
    let path = selection.into_path().map_err(|error| error.to_string())?;
    let doc = library
        .run(move |store| {
            let format = if Format::Markdown.accepts(&path) {
                Format::Markdown
            } else if Format::Text.accepts(&path) {
                Format::Text
            } else {
                return Err(invalid("Choose a Markdown or plain-text file."));
            };
            let imported = read_text(&path)?;
            let text = imported.strip_prefix('\u{feff}').unwrap_or(&imported);
            let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
            let title: String = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Imported document")
                .chars()
                .filter(|character| !character.is_control())
                .take(120)
                .collect();
            let title = if title.trim().is_empty() {
                "Imported document"
            } else {
                &title
            };
            store.create_draft(title, format, normalized, project_id)
        })
        .await?;
    Ok(Some(doc))
}

#[tauri::command]
pub async fn export_document(
    app: AppHandle,
    window: WebviewWindow,
    library: State<'_, Library>,
    id: Uuid,
    format: ExportFormat,
) -> Result<bool, String> {
    let doc = library.run(move |store| store.read_document(id)).await?;
    let (description, extensions) = format.filter();
    let selection = on_worker(move || {
        let name = file_name(&doc.summary.title, extensions[0]);
        let path = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Export document")
            .set_file_name(name)
            .add_filter(description, extensions)
            .blocking_save_file();
        Ok(path.map(|path| (path, doc.text)))
    })
    .await?;
    let Some((selection, text)) = selection else {
        return Ok(false);
    };
    let path = selection.into_path().map_err(|error| error.to_string())?;
    library
        .run(move |store| {
            let extension = path.extension().and_then(|value| value.to_str());
            if !extension
                .is_some_and(|value| extensions.iter().any(|ext| value.eq_ignore_ascii_case(ext)))
            {
                return Err(invalid(
                    "Choose a file name with the selected export extension.",
                ));
            }
            let parent = path
                .parent()
                .ok_or_else(|| invalid("Choose an existing export folder."))?;
            check_folder(store.root(), parent)?;
            write_atomic(&path, text.as_bytes())
        })
        .await?;
    Ok(true)
}

fn file_name(title: &str, extension: &str) -> String {
    format!("{}.{extension}", safe_stem(title))
}

fn safe_stem(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            other => other,
        })
        .scan(0, |bytes, character| {
            *bytes += character.len_utf8();
            (*bytes <= 120).then_some(character)
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    let device = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if name.is_empty() {
        "Untitled".into()
    } else if matches!(
        device.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        device.strip_prefix(*prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    }) {
        format!("_{name}")
    } else {
        name.into()
    }
}

fn check_folder(root: &Path, folder: &Path) -> io::Result<()> {
    let folder = folder
        .canonicalize()
        .map_err(|_| invalid("Choose an existing export folder."))?;
    if !folder.is_dir() || folder.starts_with(root.canonicalize()?) {
        return Err(invalid(
            "Choose an export folder outside the Void Writer library.",
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectExportFormat {
    Markdown,
    Text,
    Folder,
    Backup,
}

#[tauri::command]
pub async fn import_project(
    app: AppHandle,
    window: WebviewWindow,
    library: State<'_, Library>,
) -> Result<Option<Project>, String> {
    let backup: Option<PortableProject> = on_worker(move || {
        let Some(selection) = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Import a project backup")
            .add_filter("Void Writer project backup", &["voidproject"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = selection.into_path().map_err(io::Error::other)?;
        if !path.metadata()?.is_file() {
            return Err(invalid("Choose a project backup file."));
        }
        let file = File::open(path)?;
        if file.metadata()?.len() > MAX_BACKUP_BYTES {
            return Err(invalid("Project backups can be up to 128 MiB."));
        }
        serde_json::from_reader(io::BufReader::new(file.take(MAX_BACKUP_BYTES + 1)))
            .map(Some)
            .map_err(|error| {
                io::Error::other(format!("Could not read the project backup: {error}"))
            })
    })
    .await?;
    match backup {
        Some(backup) => library
            .run(move |store| store.restore_project_backup(backup))
            .await
            .map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn export_project(
    app: AppHandle,
    window: WebviewWindow,
    library: State<'_, Library>,
    id: Uuid,
    format: ProjectExportFormat,
) -> Result<Option<String>, String> {
    let (root, title) = library
        .run(move |store| {
            let project = store
                .projects()
                .into_iter()
                .find(|project| project.id == id)
                .ok_or_else(|| invalid("Project not found."))?;
            Ok((store.root().to_path_buf(), project.title))
        })
        .await?;
    let selection = on_worker(move || {
        let picker = app.dialog().file().set_parent(&window);
        let (description, extension) = match format {
            ProjectExportFormat::Markdown => ("Markdown", "md"),
            ProjectExportFormat::Text => ("Plain text", "txt"),
            ProjectExportFormat::Backup => ("Void Writer project backup", "voidproject"),
            ProjectExportFormat::Folder => {
                let Some(folder) = picker
                    .set_title("Choose a destination for the chapter folder")
                    .blocking_pick_folder()
                else {
                    return Ok(None);
                };
                let folder = folder.into_path().map_err(io::Error::other)?;
                check_folder(&root, &folder)?;
                return Ok(Some(folder));
            }
        };
        let Some(path) = picker
            .set_title("Export project")
            .set_file_name(file_name(&title, extension))
            .add_filter(description, &[extension])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(io::Error::other)?;
        if !path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case(extension))
        {
            return Err(invalid(
                "Choose a file name with the selected export extension.",
            ));
        }
        check_folder(
            &root,
            path.parent()
                .ok_or_else(|| invalid("Choose an export folder."))?,
        )?;
        Ok(Some(path))
    })
    .await?;
    let Some(path) = selection else {
        return Ok(None);
    };

    let exported = if matches!(format, ProjectExportFormat::Backup) {
        let backup = library.run(move |store| store.portable_project(id)).await?;
        on_worker(move || {
            write_stream_atomic(&path, |file| {
                {
                    let mut buffered = io::BufWriter::new(&mut *file);
                    serde_json::to_writer(&mut buffered, &backup).map_err(io::Error::other)?;
                    buffered.flush()?;
                }
                if file.metadata()?.len() > MAX_BACKUP_BYTES {
                    return Err(invalid("Project backups can be up to 128 MiB."));
                }
                Ok(())
            })?;
            Ok(path)
        })
        .await?
    } else {
        let (title, chapters) = library.run(move |store| store.project_export(id)).await?;
        on_worker(move || match format {
            ProjectExportFormat::Folder => write_chapter_folder(&path, &title, &chapters),
            _ => {
                write_manuscript(
                    &path,
                    &chapters,
                    matches!(format, ProjectExportFormat::Markdown),
                )?;
                Ok(path)
            }
        })
        .await?
    };
    Ok(Some(exported.to_string_lossy().into_owned()))
}

fn write_manuscript(path: &Path, chapters: &[ChapterExport], markdown: bool) -> io::Result<()> {
    write_stream_atomic(path, |file| {
        for (index, chapter) in chapters.iter().enumerate() {
            if index > 0 {
                file.write_all(b"\n\n")?;
            }
            if markdown {
                write!(file, "# ")?;
                for ch in chapter.title.chars() {
                    if ch.is_ascii_punctuation() {
                        write!(file, "\\")?;
                    }
                    write!(file, "{ch}")?;
                }
                file.write_all(b"\n\n")?;
            } else {
                write!(file, "{}\n\n", chapter.title)?;
            }
            file.write_all(chapter.text.trim_end_matches('\n').as_bytes())?;
        }
        file.write_all(b"\n")
    })
}

fn write_chapter_folder(
    parent: &Path,
    title: &str,
    chapters: &[ChapterExport],
) -> io::Result<PathBuf> {
    let stem = safe_stem(title);
    let stage = tempfile::Builder::new()
        .prefix(".voidwriter-export-")
        .tempdir_in(parent)?;
    let width = chapters.len().to_string().len().max(3);
    for (index, chapter) in chapters.iter().enumerate() {
        let name = format!(
            "{:0width$} - {}",
            index + 1,
            file_name(&chapter.title, "md")
        );
        write_atomic(&stage.path().join(name), chapter.text.as_bytes())?;
    }
    let mut number = 1;
    loop {
        let folder = if number == 1 {
            parent.join(&stem)
        } else {
            parent.join(format!("{stem} ({number})"))
        };
        if !folder.try_exists()? {
            fs::rename(stage.path(), &folder)?;
            return Ok(folder);
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_exports_preserve_order_and_existing_folders() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let chapters = [
            ChapterExport {
                title: "Z / draft".into(),
                text: "One\n".into(),
            },
            ChapterExport {
                title: "A draft".into(),
                text: "Two".into(),
            },
        ];
        let first = write_chapter_folder(temp.path(), "Book", &chapters)?;
        let second = write_chapter_folder(temp.path(), "Book", &chapters)?;
        assert_ne!(first, second);
        assert_eq!(
            fs::read_to_string(first.join("001 - Z _ draft.md"))?,
            "One\n"
        );
        assert_eq!(fs::read_to_string(second.join("002 - A draft.md"))?, "Two");
        let manuscript = temp.path().join("book.md");
        write_manuscript(&manuscript, &chapters, true)?;
        let contents = fs::read_to_string(manuscript)?;
        assert!(contents.find("One").unwrap() < contents.find("Two").unwrap());
        assert_eq!(safe_stem("CON"), "_CON");
        Ok(())
    }
}
