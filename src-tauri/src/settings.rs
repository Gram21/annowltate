use crate::auth::{authorize, write_new};
use crate::dialogs::{ask_three_way, on_dialog};
use crate::docs::open_path_in;
use crate::menu;
use crate::state::{App, IpcError, AUTHOR_MAX, LANGUAGE_MAX, ZOOM_MAX, ZOOM_MIN};
use crate::windows::{detached_doc, has_unsaved, is_secondary, open_target};
use annowltate_domain::DocId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub fn settle_get(app: AppHandle) -> u64 {
    app.state::<App>().settings().settle()
}

#[tauri::command]
pub fn settle_set(app: AppHandle, ms: u64) -> Result<(), IpcError> {
    Ok(app
        .state::<App>()
        .update_settings(|settings| settings.set_settle(ms))?)
}

#[tauri::command]
pub fn author_get(app: AppHandle) -> String {
    app.state::<App>().author()
}

#[tauri::command]
pub fn author_set(app: AppHandle, author: String) -> Result<(), IpcError> {
    Ok(app.state::<App>().update_settings(|settings| {
        settings.author = author.trim().chars().take(AUTHOR_MAX).collect();
    })?)
}

#[tauri::command]
pub fn language_get(app: AppHandle) -> String {
    app.state::<App>().settings().language.clone()
}

#[tauri::command]
pub fn language_set(app: AppHandle, language: String) -> Result<(), IpcError> {
    Ok(app.state::<App>().update_settings(|settings| {
        settings.language = language
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(LANGUAGE_MAX)
            .collect();
    })?)
}

#[tauri::command]
pub fn menu_set(
    app: AppHandle,
    locale: String,
    keys: HashMap<String, String>,
    disabled: Vec<String>,
) -> Result<(), IpcError> {
    menu::set(&app, &locale, &keys, &disabled).map_err(|e| IpcError {
        code: "menu.failed",
        detail: e.to_string(),
    })
}

#[tauri::command]
pub fn recent_list(app: AppHandle) -> Vec<String> {
    app.state::<App>()
        .settings()
        .recent
        .iter()
        .map(|r| {
            Path::new(&r.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| r.path.clone())
        })
        .collect()
}

#[tauri::command]
pub fn recent_open(
    app: AppHandle,
    window: tauri::WebviewWindow,
    index: usize,
) -> Result<(), IpcError> {
    let path = app
        .state::<App>()
        .settings()
        .recent
        .get(index)
        .map(|r| PathBuf::from(&r.path));
    match path {
        Some(p) => open_path_in(&app, p, open_target(window.label())).map(|_| ()),
        None => Ok(()),
    }
}

#[tauri::command]
pub fn doc_view(app: AppHandle, doc: u64) -> Option<(u32, f32)> {
    let state = app.state::<App>();
    let path = state.doc_path(DocId(doc))?;
    let settings = state.settings();
    settings.view(&path.to_string_lossy())
}

#[tauri::command]
pub fn doc_set_view(app: AppHandle, doc: u64, page: u32, zoom: f32) {
    let state = app.state::<App>();
    let Some(path) = state.doc_path(DocId(doc)) else {
        return;
    };
    state.save_settings_best_effort(|s| {
        s.set_view(
            &path.to_string_lossy(),
            page,
            zoom.clamp(ZOOM_MIN, ZOOM_MAX),
        );
    });
}

#[tauri::command]
pub async fn settings_export(
    app: AppHandle,
    name: String,
    json: String,
    ext: Option<String>,
) -> Result<bool, IpcError> {
    let ext = if ext.as_deref() == Some("md") {
        "md"
    } else {
        "json"
    };
    let picked = on_dialog(&app, move |a| {
        a.dialog()
            .file()
            .add_filter(ext.to_uppercase(), &[ext])
            .set_file_name(name)
            .blocking_save_file()
    })
    .await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    authorize(&app, &path);
    write_new(&app, &path, json.as_bytes())?;
    Ok(true)
}

fn is_web_uri(uri: &str) -> bool {
    let l = uri.to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|s| l.starts_with(s))
}

/// Host of a web link, lowercase. A `mailto:` link yields the part after `@`.
fn link_host(uri: &str) -> String {
    let l = uri.to_ascii_lowercase();
    if let Some(rest) = l.strip_prefix("mailto:") {
        let addr = rest.split(['?', ',']).next().unwrap_or("");
        return addr.rsplit('@').next().unwrap_or("").to_owned();
    }
    let rest = l.split_once("://").map_or(l.as_str(), |(_, r)| r);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = auth.rsplit('@').next().unwrap_or("");
    host.rsplit_once(':')
        .filter(|(_, port)| port.chars().all(|c| c.is_ascii_digit()))
        .map_or(host, |(h, _)| h)
        .to_owned()
}

fn format_link_labels(labels: [String; 3], host: &str) -> [String; 3] {
    let [open, always, cancel] = labels;
    [open, always.replace("{}", host), cancel]
}

/// REQ-VIW-260, REQ-VIW-270
#[tauri::command]
pub async fn open_uri(
    app: AppHandle,
    uri: String,
    message: String,
    labels: [String; 3],
) -> Result<(), IpcError> {
    if !is_web_uri(&uri) {
        return Err(IpcError {
            code: "link.scheme_blocked",
            detail: uri,
        });
    }
    let host = link_host(&uri);
    let known = app
        .state::<App>()
        .settings()
        .allowed_domains
        .contains(&host);
    if !known {
        let shown = format_link_labels(labels, &host);
        let text = format!("{message}\n\n{uri}");
        match ask_three_way(&app, text, shown).await? {
            Some(0) => {}
            Some(1) => {
                app.state::<App>()
                    .save_settings_best_effort(|s| s.allow_domain(&host));
            }
            _ => return Ok(()),
        }
    }
    tauri_plugin_opener::open_url(uri, None::<&str>).map_err(|e| IpcError {
        code: "link.open_failed",
        detail: e.to_string(),
    })
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    if !has_unsaved(&app) {
        app.exit(0);
        return;
    }
    for label in app.webview_windows().keys() {
        if detached_doc(label).is_some() || is_secondary(label) {
            let _ = app.emit_to(label.as_str(), "app:close_requested", ());
        }
    }
}

/// REQ-VIW-360
#[tauri::command]
pub fn app_print(window: tauri::WebviewWindow) -> Result<(), IpcError> {
    window.print().map_err(|e| IpcError {
        code: "print.failed",
        detail: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::dialog_choice;

    /// REQ-VIW-260
    #[test]
    fn host_is_taken_from_the_link() {
        assert_eq!(link_host("https://Example.org:8080/a?b#c"), "example.org");
        assert_eq!(link_host("https://user@example.org/"), "example.org");
        assert_eq!(link_host("http://example.org"), "example.org");
        assert_eq!(
            link_host("mailto:me@Mail.example.org?subject=x"),
            "mail.example.org"
        );
    }

    /// REQ-VIW-260, REQ-VIW-270
    #[test]
    fn placeholder_substituted_always_allow_label_matches_choice() {
        use tauri_plugin_dialog::MessageDialogResult as R;
        let labels = format_link_labels(
            [
                "Open".to_owned(),
                "Always allow {}".to_owned(),
                "Cancel".to_owned(),
            ],
            "example.org",
        );
        assert_eq!(
            dialog_choice(R::Custom("Always allow example.org".into()), &labels),
            Some(1)
        );
        assert_eq!(dialog_choice(R::Custom("Open".into()), &labels), Some(0));
        assert_eq!(dialog_choice(R::Custom("Cancel".into()), &labels), Some(2));
    }

    /// REQ-VIW-260, REQ-VIW-270
    #[test]
    fn only_web_schemes_open() {
        assert!(is_web_uri("https://example.org"));
        assert!(is_web_uri("MAILTO:a@b.c"));
        assert!(!is_web_uri("file:///etc/passwd"));
        assert!(!is_web_uri("javascript:alert(1)"));
        assert!(!is_web_uri("smb://host/share"));
    }
}
