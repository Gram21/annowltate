use crate::docs::edit_bytes;
use crate::ocr_components;
use crate::state::{run_blocking, App, IpcError};
use annowltate_domain::{DocId, DomainError, Ocr, PdfEngine};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};

const OCR_SCALE: f32 = 300.0 / 72.0;

#[derive(Serialize, Clone)]
struct OcrProgress {
    doc: u64,
    done: usize,
    total: usize,
}

fn tesseract(app: &AppHandle) -> Result<annowltate_ocr::TesseractCli, DomainError> {
    annowltate_ocr::TesseractCli::installed(&ocr_components::root(app)?)
}

#[tauri::command]
pub fn ocr_cancel(app: AppHandle) {
    app.state::<App>().ocr_cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn ocr_languages(app: AppHandle) -> Vec<String> {
    tesseract(&app).map(|t| t.languages()).unwrap_or_default()
}

#[tauri::command]
pub async fn doc_ocr(
    app: AppHandle,
    doc: u64,
    pages: Vec<u32>,
    langs: Vec<String>,
    force: bool,
) -> Result<usize, IpcError> {
    app.state::<App>()
        .ocr_cancel
        .store(false, Ordering::Relaxed);
    let worker = app.clone();
    let layers = run_blocking(move || {
        let state = worker.state::<App>();
        let ocr = tesseract(&worker)?;
        annowltate_ocr::check_languages(&langs, &ocr.languages())?;
        Ok(annowltate_ocr::recognize_pages(
            &pages,
            force,
            || state.ocr_cancel.load(Ordering::Relaxed),
            |page| {
                Ok(!state
                    .engine
                    .text_in(DocId(doc), page, [0.0, 0.0, 100_000.0, 100_000.0])?
                    .trim()
                    .is_empty())
            },
            |page| {
                Ocr::recognize_cancellable(
                    &ocr,
                    &state.engine.render(DocId(doc), page, OCR_SCALE)?,
                    &langs,
                    &|| state.ocr_cancel.load(Ordering::Relaxed),
                )
            },
            |done, total| {
                let _ = worker.emit("ocr:progress", OcrProgress { doc, done, total });
            },
        )?)
    })
    .await?;
    if layers.is_empty() {
        return Ok(0);
    }
    let count = layers.len();
    run_blocking(move || {
        edit_bytes(&app, doc, |b| {
            let mut current = b.to_vec();
            for (page, words) in &layers {
                current = annowltate_pdf::add_text_layer(&current, *page, words, OCR_SCALE)?;
            }
            Ok(current)
        })
    })
    .await?;
    Ok(count)
}
