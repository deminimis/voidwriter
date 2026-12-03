#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod commands;
mod files;
#[cfg(target_os = "macos")]
mod macos;
mod storage;

use commands::Library;
use tauri::Manager;

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = macos::with_application_menu(builder);

    builder
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(Library::new(app.path().app_local_data_dir()?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace,
            commands::open_document,
            commands::new_document,
            commands::duplicate_document,
            commands::save_document,
            commands::rename_document,
            commands::star_document,
            commands::archive_document,
            commands::save_preferences,
            commands::list_projects,
            commands::create_project,
            commands::rename_project,
            commands::move_chapter,
            commands::reorder_chapter,
            commands::search_manuscript,
            commands::list_snapshots,
            commands::read_snapshot,
            commands::make_snapshot,
            commands::restore_snapshot,
            files::import_document,
            files::export_document,
            files::import_project,
            files::export_project,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Void Writer");
}
