//! Discoverable application actions. Quit and Close keep the existing draft-save handshake.
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem as Item, Submenu},
    AppHandle, Emitter, Manager, Runtime,
};

fn action(id: &str) -> Option<&'static str> {
    match id {
        "sthira-search" => Some("search"),
        "sthira-settings" => Some("settings"),
        "sthira-appearance" => Some("appearance"),
        "sthira-help" => Some("help"),
        "sthira-documentation" => Some("documentation"),
        "sthira-shortcuts" => Some("shortcuts"),
        "sthira-changelog" => Some("changelog"),
        _ => None,
    }
}

pub fn install<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    let settings = MenuItem::with_id(
        app,
        "sthira-settings",
        "Settings…",
        true,
        Some("CmdOrCtrl+,"),
    )?;
    // AppKit's standard Quit and Dock Quit share the native termination guard.
    #[cfg(target_os = "macos")]
    let quit = Item::quit(app, Some("Quit Sthira"))?;
    #[cfg(not(target_os = "macos"))]
    let quit = MenuItem::with_id(app, "sthira-quit", "Quit Sthira", true, Some("CmdOrCtrl+Q"))?;
    #[cfg(target_os = "macos")]
    menu.append(&Submenu::with_items(
        app,
        "Sthira",
        true,
        &[
            &Item::about(
                app,
                Some("About Sthira"),
                Some(tauri::menu::AboutMetadata {
                    name: Some("Sthira".into()),
                    version: Some(app.package_info().version.to_string()),
                    ..Default::default()
                }),
            )?,
            &settings,
            &Item::separator(app)?,
            &Item::services(app, None)?,
            &Item::separator(app)?,
            &Item::hide(app, None)?,
            &Item::hide_others(app, None)?,
            &Item::separator(app)?,
            &quit,
        ],
    )?)?;
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[&MenuItem::with_id(
            app,
            "sthira-search",
            "Search workspace…",
            true,
            Some("CmdOrCtrl+K"),
        )?],
    )?;
    #[cfg(not(target_os = "macos"))]
    file.append(&settings)?;
    file.append(&Item::separator(app)?)?;
    // Cmd/Ctrl+W belongs to document tabs, not to the application window.
    file.append(&MenuItem::with_id(
        app,
        "sthira-close-window",
        "Close window",
        true,
        Some("CmdOrCtrl+Shift+W"),
    )?)?;
    #[cfg(not(target_os = "macos"))]
    file.append(&quit)?;
    menu.append(&file)?;
    #[cfg(target_os = "macos")]
    menu.append(&Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &Item::undo(app, None)?,
            &Item::redo(app, None)?,
            &Item::separator(app)?,
            &Item::cut(app, None)?,
            &Item::copy(app, None)?,
            &Item::paste(app, None)?,
            &Item::select_all(app, None)?,
        ],
    )?)?;
    menu.append(&Submenu::with_items(
        app,
        "View",
        true,
        &[
            &MenuItem::with_id(app, "sthira-appearance", "Appearance…", true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                "sthira-fullscreen",
                "Toggle full screen",
                true,
                None::<&str>,
            )?,
        ],
    )?)?;
    #[cfg(target_os = "macos")]
    menu.append(&Submenu::with_items(
        app,
        "Window",
        true,
        &[&Item::minimize(app, None)?, &Item::maximize(app, None)?],
    )?)?;
    menu.append(&Submenu::with_items(
        app,
        "Help",
        true,
        &[
            &MenuItem::with_id(app, "sthira-help", "Workspace help", true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                "sthira-documentation",
                "Sthira user guide",
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(
                app,
                "sthira-shortcuts",
                "Keyboard shortcuts",
                true,
                None::<&str>,
            )?,
            &Item::separator(app)?,
            &MenuItem::with_id(app, "sthira-changelog", "What's new", true, None::<&str>)?,
        ],
    )?)?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "sthira-quit" => app.exit(0),
        "sthira-close-window" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            }
        }
        "sthira-fullscreen" => {
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(fullscreen) = window.is_fullscreen() {
                    let _ = window.set_fullscreen(!fullscreen);
                }
            }
        }
        id => {
            if let Some(action) = action(id) {
                let _ = app.emit("sthira-menu-action", action);
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_presentation_actions_are_forwarded_to_the_renderer() {
        assert_eq!(super::action("sthira-documentation"), Some("documentation"));
        assert_eq!(super::action("sthira-changelog"), Some("changelog"));
        // Exit and window close must use Tauri's guarded native lifecycle, never a renderer action.
        assert_eq!(super::action("sthira-quit"), None);
        assert_eq!(super::action("sthira-close-window"), None);
        assert_eq!(super::action("cmd_clear_vault"), None);
    }
}
