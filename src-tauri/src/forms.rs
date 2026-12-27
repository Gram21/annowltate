use crate::docs::edit_bytes;
use crate::state::{run_blocking, App, IpcError};
use annowltate_domain::{DocId, PdfEngine};
use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct FormFieldDto {
    id: u32,
    kind: &'static str,
    name: String,
    value: String,
    checked: bool,
    multiline: bool,
    rect: [f32; 4],
    options: Vec<String>,
}

#[tauri::command]
pub async fn doc_form_fields(app: AppHandle, doc: u64) -> Result<Vec<Vec<FormFieldDto>>, IpcError> {
    run_blocking(move || {
        let bytes = app.state::<App>().engine.save(DocId(doc))?;
        Ok(annowltate_pdf::all_form_fields(&bytes)?
            .into_iter()
            .map(|page| {
                page.into_iter()
                    .map(|f| FormFieldDto {
                        id: f.id,
                        kind: f.kind,
                        name: f.name,
                        value: f.value,
                        checked: f.checked,
                        multiline: f.multiline,
                        rect: f.rect,
                        options: f.options,
                    })
                    .collect()
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub fn doc_form_set(app: AppHandle, doc: u64, id: u32, value: String) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| annowltate_pdf::set_form_field(b, id, &value))
}

#[tauri::command]
pub fn doc_form_reset(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    edit_bytes(&app, doc, annowltate_pdf::reset_form)
}

#[tauri::command]
pub fn doc_form_flatten(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    edit_bytes(&app, doc, annowltate_pdf::flatten_form)
}
