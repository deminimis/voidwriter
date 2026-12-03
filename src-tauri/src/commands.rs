use crate::storage::{
    self, Cursor, Document, Format, Preferences, Project, SearchHit, SnapshotInfo, Store, Summary,
    Workspace,
};
use std::{
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tauri::State;
use uuid::Uuid;

#[derive(Clone)]
pub struct Library {
    root: PathBuf,
    store: Arc<Mutex<Option<Store>>>,
    search_sequence: Arc<AtomicU64>,
}

impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            store: Arc::default(),
            search_sequence: Arc::default(),
        }
    }

    pub async fn run<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Store) -> io::Result<T> + Send + 'static,
    ) -> Result<T, String> {
        let library = self.clone();
        on_worker(move || {
            let mut locked = library
                .store
                .lock()
                .map_err(|_| io::Error::other("The library is unavailable."))?;
            if locked.is_none() {
                *locked = Some(Store::open(library.root)?);
            }
            operation(locked.as_mut().expect("store was initialized"))
        })
        .await
    }
}

pub async fn on_worker<T: Send + 'static>(
    operation: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn workspace(library: State<'_, Library>) -> Result<Workspace, String> {
    library.run(Store::workspace).await
}

#[tauri::command]
pub async fn open_document(library: State<'_, Library>, id: Uuid) -> Result<Document, String> {
    library.run(move |store| store.select_document(id)).await
}

#[tauri::command]
pub async fn new_document(
    library: State<'_, Library>,
    format: Format,
    project_id: Option<Uuid>,
) -> Result<Document, String> {
    library
        .run(move |store| {
            let title = if project_id.is_some() {
                "Untitled chapter"
            } else {
                "Untitled"
            };
            store.create_draft(title, format, String::new(), project_id)
        })
        .await
}

#[tauri::command]
pub async fn duplicate_document(library: State<'_, Library>, id: Uuid) -> Result<Document, String> {
    library.run(move |store| store.duplicate_document(id)).await
}

#[tauri::command]
pub async fn save_document(
    library: State<'_, Library>,
    id: Uuid,
    text: Option<String>,
    cursor: Cursor,
) -> Result<u64, String> {
    library
        .run(move |store| store.save_document(id, text, cursor))
        .await
}

#[tauri::command]
pub async fn rename_document(
    library: State<'_, Library>,
    id: Uuid,
    title: String,
) -> Result<Summary, String> {
    library
        .run(move |store| store.rename_document(id, &title))
        .await
}

#[tauri::command]
pub async fn star_document(
    library: State<'_, Library>,
    id: Uuid,
    starred: bool,
) -> Result<Summary, String> {
    library
        .run(move |store| store.star_document(id, starred))
        .await
}

#[tauri::command]
pub async fn archive_document(
    library: State<'_, Library>,
    id: Uuid,
    archived: bool,
) -> Result<Summary, String> {
    library
        .run(move |store| store.archive_document(id, archived))
        .await
}

#[tauri::command]
pub async fn save_preferences(
    library: State<'_, Library>,
    preferences: Preferences,
) -> Result<(), String> {
    library
        .run(move |store| store.save_preferences(preferences))
        .await
}

#[tauri::command]
pub async fn list_projects(library: State<'_, Library>) -> Result<Vec<Project>, String> {
    library.run(|store| Ok(store.projects())).await
}

#[tauri::command]
pub async fn create_project(library: State<'_, Library>, title: String) -> Result<Project, String> {
    library.run(move |store| store.create_project(title)).await
}

#[tauri::command]
pub async fn rename_project(
    library: State<'_, Library>,
    id: Uuid,
    title: String,
) -> Result<Project, String> {
    library
        .run(move |store| store.rename_project(id, &title))
        .await
}

#[tauri::command]
pub async fn move_chapter(
    library: State<'_, Library>,
    id: Uuid,
    project_id: Option<Uuid>,
) -> Result<Summary, String> {
    library
        .run(move |store| store.move_chapter(id, project_id))
        .await
}

#[tauri::command]
pub async fn reorder_chapter(
    library: State<'_, Library>,
    project_id: Uuid,
    id: Uuid,
    step: i8,
) -> Result<Project, String> {
    library
        .run(move |store| store.reorder_chapter(project_id, id, step))
        .await
}

#[tauri::command]
pub async fn search_manuscript(
    library: State<'_, Library>,
    query: String,
    project_id: Option<Uuid>,
) -> Result<Vec<SearchHit>, String> {
    let sequence = Arc::clone(&library.search_sequence);
    let request = sequence.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let paths = library
        .run(move |store| store.search_paths(project_id))
        .await?;
    on_worker(move || {
        storage::search_manuscript(paths, &query, || {
            sequence.load(Ordering::Relaxed) != request
        })
    })
    .await
}

#[tauri::command]
pub async fn list_snapshots(
    library: State<'_, Library>,
    id: Uuid,
) -> Result<Vec<SnapshotInfo>, String> {
    library.run(move |store| store.snapshots(id)).await
}

#[tauri::command]
pub async fn read_snapshot(
    library: State<'_, Library>,
    id: Uuid,
    snapshot_id: Uuid,
) -> Result<String, String> {
    library
        .run(move |store| store.snapshot_text(id, snapshot_id))
        .await
}

#[tauri::command]
pub async fn make_snapshot(
    library: State<'_, Library>,
    id: Uuid,
    label: Option<String>,
) -> Result<SnapshotInfo, String> {
    library
        .run(move |store| store.make_snapshot(id, label))
        .await
}

#[tauri::command]
pub async fn restore_snapshot(
    library: State<'_, Library>,
    id: Uuid,
    snapshot_id: Uuid,
) -> Result<Document, String> {
    library
        .run(move |store| store.restore_snapshot(id, snapshot_id))
        .await
}
