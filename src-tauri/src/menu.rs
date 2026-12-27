use std::collections::HashMap;
use std::sync::OnceLock;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager};

const EN: &str = include_str!("../../src/locales/en.json");
const DE: &str = include_str!("../../src/locales/de.json");
static EN_LABELS: OnceLock<HashMap<String, String>> = OnceLock::new();
static DE_LABELS: OnceLock<HashMap<String, String>> = OnceLock::new();
pub const COMMAND_EVENT: &str = "menu:command";
const WINDOW_CLOSE: &str = "window.close";
const SEP: (&str, &str) = ("-", "");
const MAC_ONLY: [&str; 4] = ["@services", "@hide", "@hideOthers", "@showAll"];

type Entries = &'static [(&'static str, &'static str)];

/// REQ-CFG-65: native menus as (title key, entries). An entry is a command id from `src/model/commands.ts`
/// with its label key, a separator, `window.close`, or an `@` item that the operating system implements.
const MENUS: [(&str, Entries); 9] = [
    (
        "",
        &[
            ("help.about", "cmd.about"),
            SEP,
            ("settings", "cmd.settings"),
            SEP,
            ("@services", "menu.services"),
            SEP,
            ("@hide", "menu.hide"),
            ("@hideOthers", "menu.hideOthers"),
            ("@showAll", "menu.showAll"),
            SEP,
            ("@quit", "menu.quit"),
        ],
    ),
    (
        "menu.file",
        &[
            ("window.new", "cmd.windowNew"),
            ("open", "cmd.open"),
            ("session.restore", "cmd.sessionRestore"),
            SEP,
            ("save", "cmd.save"),
            ("saveAs", "cmd.saveAs"),
            ("annot.exportMarkdown", "cmd.annotExportMarkdown"),
            SEP,
            ("file.print", "cmd.print"),
            ("file.printSelection", "cmd.printSelection"),
            SEP,
            ("tab.close", "cmd.closeTab"),
        ],
    ),
    (
        "menu.edit",
        &[
            ("undo", "cmd.undo"),
            ("redo", "cmd.redo"),
            SEP,
            ("@cut", "menu.cut"),
            ("@copy", "menu.copy"),
            ("@paste", "menu.paste"),
            ("@selectAll", "menu.selectAll"),
            SEP,
            ("find", "cmd.find"),
            ("findNext", "cmd.findNext"),
            ("findPrev", "cmd.findPrev"),
        ],
    ),
    (
        "menu.view",
        &[
            ("view.continuous", "view.continuous"),
            ("view.single", "view.single"),
            ("view.spread", "view.spread"),
            ("view.grid", "view.grid"),
            SEP,
            ("zoomIn", "cmd.zoomIn"),
            ("zoomOut", "cmd.zoomOut"),
            ("fitWidth", "cmd.fitWidth"),
            ("fitPage", "cmd.fitPage"),
            SEP,
            ("sidebar", "cmd.sidebar"),
            ("outline", "cmd.outline"),
            ("annotations", "cmd.annotations"),
            SEP,
            ("presentation", "cmd.presentation"),
            ("theme", "cmd.theme"),
            ("view.invertPages", "cmd.invertPages"),
        ],
    ),
    (
        "menu.go",
        &[
            ("prevPage", "cmd.prevPage"),
            ("nextPage", "cmd.nextPage"),
            ("firstPage", "cmd.firstPage"),
            ("lastPage", "cmd.lastPage"),
            SEP,
            ("back", "cmd.back"),
            ("forward", "cmd.forward"),
        ],
    ),
    (
        "menu.tab",
        &[
            ("tab.new", "cmd.tabNew"),
            ("tab.reopenClosed", "cmd.reopenTab"),
            SEP,
            ("tab.next", "cmd.nextTab"),
            ("tab.prev", "cmd.prevTab"),
            SEP,
            ("tab.pin", "cmd.tabPin"),
            ("tab.detach", "cmd.tabDetach"),
        ],
    ),
    (
        "menu.tools",
        &[
            ("select", "cmd.select"),
            ("highlight", "cmd.highlight"),
            SEP,
            ("rotateCcw", "cmd.rotateCcw"),
            ("rotateCw", "cmd.rotateCw"),
            SEP,
            ("redact", "cmd.redact"),
            ("redact.markText", "cmd.redactText"),
            ("redact.markMatches", "cmd.redactMatches"),
            ("redact.apply", "cmd.redactApply"),
            SEP,
            ("form.reset", "cmd.formReset"),
            ("form.flatten", "cmd.formFlatten"),
            SEP,
            ("ribbon.sign", "ribbon.sign"),
            SEP,
            ("metadata", "cmd.metadata"),
            ("ocr", "cmd.ocr"),
            ("pdfaCheck", "cmd.pdfaCheck"),
            ("pdfaConvert", "cmd.pdfaConvert"),
        ],
    ),
    (
        "menu.window",
        &[
            ("@minimize", "menu.minimize"),
            SEP,
            (WINDOW_CLOSE, "menu.closeWindow"),
        ],
    ),
    ("menu.help", &[("help.checkUpdates", "cmd.checkUpdates")]),
];

pub(crate) fn labels(locale: &str) -> &'static HashMap<String, String> {
    if locale.split('-').next() == Some("de") {
        DE_LABELS.get_or_init(|| serde_json::from_str(DE).unwrap_or_default())
    } else {
        EN_LABELS.get_or_init(|| serde_json::from_str(EN).unwrap_or_default())
    }
}

pub(crate) fn label<'a>(locale: &str, key: &'a str) -> &'a str {
    labels(locale).get(key).map(String::as_str).unwrap_or(key)
}

fn is_command(id: &str) -> bool {
    id != WINDOW_CLOSE
        && MENUS
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .any(|(e, _)| *e == id && !e.starts_with('@') && *e != "-")
}

/// Turns a frontend shortcut such as `mod+shift+s` into a native accelerator. Only macOS gets one.
/// WKWebView gets the key first. The menu item runs only if the page does not call `preventDefault`,
/// and the frontend key handler calls it for every bound shortcut, so a shortcut runs once.
fn accelerator(key: &str) -> Option<String> {
    cfg!(target_os = "macos").then(|| key.replacen("mod+", "CmdOrCtrl+", 1))
}

fn append(
    app: &AppHandle,
    menu: &Submenu<tauri::Wry>,
    id: &str,
    label: &str,
    keys: &HashMap<String, String>,
    disabled: &[String],
) -> tauri::Result<()> {
    let text = Some(label);
    match id {
        "-" => menu.append(&PredefinedMenuItem::separator(app)?),
        "@services" => menu.append(&PredefinedMenuItem::services(app, text)?),
        "@hide" => menu.append(&PredefinedMenuItem::hide(app, text)?),
        "@hideOthers" => menu.append(&PredefinedMenuItem::hide_others(app, text)?),
        "@showAll" => menu.append(&PredefinedMenuItem::show_all(app, text)?),
        "@quit" => menu.append(&PredefinedMenuItem::quit(app, text)?),
        "@cut" => menu.append(&PredefinedMenuItem::cut(app, text)?),
        "@copy" => menu.append(&PredefinedMenuItem::copy(app, text)?),
        "@paste" => menu.append(&PredefinedMenuItem::paste(app, text)?),
        "@selectAll" => menu.append(&PredefinedMenuItem::select_all(app, text)?),
        "@minimize" => menu.append(&PredefinedMenuItem::minimize(app, text)?),
        _ => {
            let enabled = !disabled.iter().any(|d| d == id);
            let accel = keys.get(id).and_then(|k| accelerator(k));
            menu.append(&MenuItem::with_id(app, id, label, enabled, accel)?)
        }
    }
}

/// REQ-CFG-60, REQ-CFG-65, REQ-PLT-15
pub fn build(
    app: &AppHandle,
    locale: &str,
    keys: &HashMap<String, String>,
    disabled: &[String],
) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for (title, entries) in MENUS {
        let name = if title.is_empty() {
            app.package_info().name.as_str()
        } else {
            label(locale, title)
        };
        let sub = Submenu::new(app, name, true)?;
        let mut last = "-";
        for &(id, key) in entries {
            if (!cfg!(target_os = "macos") && MAC_ONLY.contains(&id)) || (id == "-" && last == "-")
            {
                continue;
            }
            append(app, &sub, id, label(locale, key), keys, disabled)?;
            last = id;
        }
        #[cfg(target_os = "macos")]
        match title {
            "menu.window" => sub.set_as_windows_menu_for_nsapp()?,
            "menu.help" => sub.set_as_help_menu_for_nsapp()?,
            _ => {}
        }
        menu.append(&sub)?;
    }
    Ok(menu)
}

pub fn set(
    app: &AppHandle,
    locale: &str,
    keys: &HashMap<String, String>,
    disabled: &[String],
) -> tauri::Result<()> {
    app.set_menu(build(app, locale, keys, disabled)?)?;
    Ok(())
}

pub fn on_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    let Some(window) = focused_window(app) else {
        return;
    };
    if id == WINDOW_CLOSE {
        let _ = window.close();
    } else if is_command(id) {
        let _ = window.emit_to(window.label(), COMMAND_EVENT, id);
    }
}

fn focused_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    app.webview_windows()
        .into_values()
        .find(|w| w.is_focused().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::{accelerator, is_command, labels, MENUS};

    const COMMANDS_TS: &str = include_str!("../../src/model/commands.ts");

    fn ids() -> Vec<&'static str> {
        MENUS
            .iter()
            .flat_map(|(_, e)| e.iter().map(|(id, _)| *id))
            .collect()
    }

    /// Accelerators of the predefined items in `MENUS`. A frontend shortcut on one of them would block the item.
    const NATIVE_ACCELERATORS: [&str; 7] = [
        "mod+c", "mod+x", "mod+v", "mod+a", "mod+m", "mod+q", "mod+h",
    ];

    #[test]
    fn native_accelerators_leave_frontend_shortcuts_alone() {
        let frontend: Vec<&str> = COMMANDS_TS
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

    /// REQ-CFG-60: every menu title and item has a label in both locales.
    #[test]
    fn every_entry_has_a_label_in_both_locales() {
        let keys = MENUS
            .iter()
            .flat_map(|(title, e)| std::iter::once(*title).chain(e.iter().map(|(_, key)| *key)));
        for key in keys.filter(|k| !k.is_empty()) {
            assert!(labels("en").contains_key(key), "{key}");
            assert!(labels("de").contains_key(key), "{key}");
        }
    }

    /// REQ-CFG-65: every menu command is a registered command with the same label.
    #[test]
    fn menu_commands_are_registered_commands() {
        for (id, key) in MENUS.iter().flat_map(|(_, e)| e.iter()) {
            if is_command(id) {
                let entry = format!("{{ id: \"{id}\", label: \"{key}\"");
                assert!(COMMANDS_TS.contains(&entry), "{entry}");
            }
        }
    }

    /// REQ-CFG-65: the native menu holds the key commands and every command with a default shortcut.
    #[test]
    fn native_menu_holds_the_key_commands() {
        let ids = ids();
        let key_commands = [
            "open",
            "save",
            "saveAs",
            "file.print",
            "tab.close",
            "undo",
            "redo",
            "@cut",
            "@copy",
            "@paste",
            "@selectAll",
            "find",
            "zoomIn",
            "zoomOut",
            "fitWidth",
            "fitPage",
            "view.continuous",
            "view.grid",
            "sidebar",
            "theme",
            "prevPage",
            "nextPage",
            "tab.next",
            "tab.prev",
            "redact",
            "ribbon.sign",
            "form.reset",
            "@minimize",
            "window.close",
            "help.checkUpdates",
            "help.about",
            "settings",
            "@hide",
            "@quit",
        ];
        for id in key_commands {
            assert!(ids.contains(&id), "{id}");
        }
        for line in COMMANDS_TS.lines().filter(|l| l.contains("keys: [")) {
            let id = line.split('"').nth(1).unwrap();
            assert!(ids.contains(&id), "{id}");
        }
    }

    /// REQ-CFG-65: menu events route only known command ids to the frontend.
    #[test]
    fn only_menu_commands_reach_the_frontend() {
        assert!(is_command("save"));
        assert!(is_command("settings"));
        assert!(!is_command("window.close"));
        assert!(!is_command("@quit"));
        assert!(!is_command("-"));
        assert!(!is_command("settings.reset"));
    }

    /// REQ-PLT-15: the app menu shows Hide, Hide Others and Show All between Settings and Quit.
    #[test]
    fn app_menu_hides_between_settings_and_quit() {
        let ids: Vec<&str> = MENUS[0].1.iter().map(|(id, _)| *id).collect();
        let at = |id| ids.iter().position(|i| *i == id).unwrap();
        assert!(at("settings") < at("@hide"));
        assert_eq!(
            [at("@hideOthers"), at("@showAll")],
            [at("@hide") + 1, at("@hide") + 2]
        );
        assert!(at("@showAll") < at("@quit"));
    }

    #[test]
    fn shortcuts_become_accelerators_on_macos() {
        let expected = cfg!(target_os = "macos").then(|| "CmdOrCtrl+shift+s".to_string());
        assert_eq!(accelerator("mod+shift+s"), expected);
    }
}
