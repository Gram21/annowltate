use std::collections::HashMap;
use tauri::menu::{IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager};

const EN: &str = include_str!("../../src/locales/en.json");
const DE: &str = include_str!("../../src/locales/de.json");
pub const COMMAND_EVENT: &str = "menu:command";
const WINDOW_CLOSE: &str = "window.close";
const COMMANDS: [&str; 5] = [
    "help.about",
    "settings",
    "undo",
    "redo",
    "help.checkUpdates",
];

fn labels(locale: &str) -> HashMap<String, String> {
    let json = if locale.split('-').next() == Some("de") {
        DE
    } else {
        EN
    };
    serde_json::from_str(json).unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn hide_items(
    app: &AppHandle,
    t: &dyn Fn(&str) -> String,
) -> tauri::Result<Vec<PredefinedMenuItem<tauri::Wry>>> {
    Ok(vec![
        PredefinedMenuItem::hide(app, Some(t("menu.hide").as_str()))?,
        PredefinedMenuItem::hide_others(app, Some(t("menu.hideOthers").as_str()))?,
        PredefinedMenuItem::show_all(app, Some(t("menu.showAll").as_str()))?,
    ])
}

#[cfg(not(target_os = "macos"))]
fn hide_items(
    _: &AppHandle,
    _: &dyn Fn(&str) -> String,
) -> tauri::Result<Vec<PredefinedMenuItem<tauri::Wry>>> {
    Ok(Vec::new())
}

/// REQ-CFG-60
pub fn build(app: &AppHandle, locale: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let text = labels(locale);
    let t = |key: &str| text.get(key).cloned().unwrap_or_else(|| key.to_string());
    let item = |id: &str, key: &str| MenuItem::with_id(app, id, t(key), true, None::<&str>);
    let sep = || PredefinedMenuItem::separator(app);
    let about = item(COMMANDS[0], "cmd.about")?;
    let settings = item(COMMANDS[1], "cmd.settings")?;
    let quit = PredefinedMenuItem::quit(app, Some(t("menu.quit").as_str()))?;
    let (sep_top, sep_hide, sep_quit) = (sep()?, sep()?, sep()?);
    let hide = hide_items(app, &t)?;
    let mut app_items: Vec<&dyn IsMenuItem<tauri::Wry>> =
        vec![&about, &sep_top, &settings, &sep_hide];
    app_items.extend(hide.iter().map(|i| i as &dyn IsMenuItem<tauri::Wry>));
    if !hide.is_empty() {
        app_items.push(&sep_quit);
    }
    app_items.push(&quit);
    let app_menu = Submenu::with_items(app, app.package_info().name.clone(), true, &app_items)?;
    let undo = item(COMMANDS[2], "cmd.undo")?;
    let redo = item(COMMANDS[3], "cmd.redo")?;
    let edit = Submenu::with_items(
        app,
        t("menu.edit"),
        true,
        &[
            &undo,
            &redo,
            &sep()?,
            &PredefinedMenuItem::cut(app, Some(t("menu.cut").as_str()))?,
            &PredefinedMenuItem::copy(app, Some(t("menu.copy").as_str()))?,
            &PredefinedMenuItem::paste(app, Some(t("menu.paste").as_str()))?,
            &PredefinedMenuItem::select_all(app, Some(t("menu.selectAll").as_str()))?,
        ],
    )?;
    let minimize = PredefinedMenuItem::minimize(app, Some(t("menu.minimize").as_str()))?;
    let close = item(WINDOW_CLOSE, "menu.closeWindow")?;
    let window = Submenu::with_items(app, t("menu.window"), true, &[&minimize, &close])?;
    let check = item(COMMANDS[4], "cmd.checkUpdates")?;
    let help = Submenu::with_items(app, t("menu.help"), true, &[&check])?;
    Menu::with_items(app, &[&app_menu, &edit, &window, &help])
}

pub fn set_language(app: &AppHandle, locale: &str) -> tauri::Result<()> {
    app.set_menu(build(app, locale)?)?;
    Ok(())
}

pub fn on_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    if id == WINDOW_CLOSE {
        if let Some(window) = focused_window(app) {
            let _ = window.close();
        }
        return;
    }
    if !COMMANDS.contains(&id) {
        return;
    }
    if let Some(window) = focused_window(app) {
        let _ = window.emit(COMMAND_EVENT, id);
    }
}

fn focused_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    app.webview_windows()
        .into_values()
        .find(|w| w.is_focused().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::labels;

    /// Accelerators of the predefined items in `build`. macOS resolves them before the WebView sees the key.
    const NATIVE_ACCELERATORS: [&str; 6] = ["mod+c", "mod+x", "mod+v", "mod+a", "mod+m", "mod+q"];

    #[test]
    fn native_accelerators_leave_frontend_shortcuts_alone() {
        let frontend: Vec<&str> = include_str!("../../src/model/commands.ts")
            .split('"')
            .filter(|s| s.starts_with("mod+"))
            .collect();
        assert!(frontend.contains(&"mod+w"));
        for key in NATIVE_ACCELERATORS {
            assert!(!frontend.contains(&key), "{key}");
        }
    }

    /// REQ-CFG-60: the menu labels follow the active language and fall back to English.
    #[test]
    fn labels_follow_the_language() {
        assert_eq!(labels("de-DE")["menu.edit"], "Bearbeiten");
        assert_eq!(labels("de")["cmd.undo"], "Rückgängig");
        assert_eq!(labels("en")["menu.edit"], "Edit");
        assert_eq!(labels("fr")["menu.edit"], "Edit");
    }

    /// REQ-CFG-60: every menu command has a label in both locales.
    #[test]
    fn every_command_has_a_label_in_both_locales() {
        let keys = [
            "cmd.about",
            "cmd.settings",
            "cmd.undo",
            "cmd.redo",
            "cmd.checkUpdates",
        ];
        for key in keys {
            assert!(labels("en").contains_key(key), "{key}");
            assert!(labels("de").contains_key(key), "{key}");
        }
    }
}
