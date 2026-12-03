use tauri::{
    menu::{Menu, MenuItem, SubmenuBuilder},
    Builder, Manager, Wry,
};

const QUIT: &str = "void-writer-quit";

pub fn with_application_menu(builder: Builder<Wry>) -> Builder<Wry> {
    builder
        .menu(|app| {
            let menu = Menu::default(app)?;
            let quit = MenuItem::with_id(app, QUIT, "Quit Void Writer", true, Some("Cmd+Q"))?;
            let application = SubmenuBuilder::new(app, app.package_info().name.clone())
                .about(None)
                .separator()
                .services()
                .separator()
                .hide()
                .hide_others()
                .separator()
                .item(&quit)
                .build()?;
            menu.remove_at(0)?;
            menu.prepend(&application)?;
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            if event.id().as_ref() == QUIT {
                if let Some(window) = app.get_webview_window("main") {
                    if let Err(error) = window.close() {
                        eprintln!("Could not close the editor: {error}");
                    }
                } else {
                    app.exit(0);
                }
            }
        })
}
