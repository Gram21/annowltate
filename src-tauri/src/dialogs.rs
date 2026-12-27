use crate::auth::authorize;
use crate::state::{run_blocking, IpcError};
use annowltate_domain::SourceFiles;
use annowltate_watch::FsSource;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};

pub(crate) const PDF_FILTER: (&str, &[&str]) = ("PDF", &["pdf"]);

pub(crate) async fn on_dialog<T: Send + 'static>(
    app: &AppHandle,
    ask: impl FnOnce(AppHandle) -> T + Send + 'static,
) -> Result<T, IpcError> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || ask(app))
        .await
        .map_err(|e| IpcError {
            code: "dialog.failed",
            detail: e.to_string(),
        })
}

pub(crate) fn pdf_dialog(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let (name, extensions) = PDF_FILTER;
    app.dialog().file().add_filter(name, extensions)
}

/// The dialog plugin reports a custom-labelled button as `Custom(label)`, so map the answer back to a button index.
pub(crate) fn dialog_choice(answer: MessageDialogResult, labels: &[String; 3]) -> Option<usize> {
    match answer {
        MessageDialogResult::Yes => Some(0),
        MessageDialogResult::No => Some(1),
        MessageDialogResult::Custom(label) => labels.iter().position(|l| *l == label),
        _ => None,
    }
}

pub(crate) fn ask_unsaved(
    app: &AppHandle,
    message: String,
    labels: [String; 3],
) -> MessageDialogResult {
    let [yes, no, cancel] = labels;
    app.dialog()
        .message(message)
        .buttons(MessageDialogButtons::YesNoCancelCustom(yes, no, cancel))
        .blocking_show_with_result()
}

pub(crate) async fn ask_three_way(
    app: &AppHandle,
    message: String,
    labels: [String; 3],
) -> Result<Option<usize>, IpcError> {
    let shown = labels.clone();
    let answer = on_dialog(app, move |a| ask_unsaved(&a, message, labels)).await?;
    Ok(dialog_choice(answer, &shown))
}

pub(crate) async fn pick_and_read_pdfs(app: &AppHandle) -> Result<Option<Vec<Vec<u8>>>, IpcError> {
    let picked = on_dialog(app, |a| pdf_dialog(&a).blocking_pick_files()).await?;
    let paths: Vec<PathBuf> = picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect();
    if paths.is_empty() {
        return Ok(None);
    }
    let app = app.clone();
    let files = run_blocking(move || {
        for p in &paths {
            authorize(&app, p);
        }
        paths
            .iter()
            .map(|p| FsSource.read_all(p).map_err(IpcError::from))
            .collect::<Result<Vec<_>, _>>()
    })
    .await?;
    Ok(Some(files))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::is_pdf;
    use std::path::Path;

    /// REQ-VIW-10: the open dialog offers PDF files only, and every extension it lists is a PDF on drop.
    #[test]
    fn open_dialog_filters_pdf_files() {
        let (name, extensions) = PDF_FILTER;
        assert_eq!(name, "PDF");
        assert_eq!(extensions, ["pdf"]);
        assert!(extensions
            .iter()
            .all(|e| is_pdf(Path::new(&format!("a.{e}")))));
    }

    /// REQ-VIW-260, REQ-VIW-270
    #[test]
    fn custom_button_label_maps_to_its_index() {
        use tauri_plugin_dialog::MessageDialogResult as R;
        let labels = ["Open".to_owned(), "Always".to_owned(), "Cancel".to_owned()];
        assert_eq!(dialog_choice(R::Custom("Open".into()), &labels), Some(0));
        assert_eq!(dialog_choice(R::Custom("Always".into()), &labels), Some(1));
        assert_eq!(dialog_choice(R::Custom("Cancel".into()), &labels), Some(2));
        assert_eq!(dialog_choice(R::Yes, &labels), Some(0));
        assert_eq!(dialog_choice(R::Cancel, &labels), None);
    }
}
