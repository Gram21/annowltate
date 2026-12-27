use crate::auth::{authorize, save_and_open, write_new};
use crate::dialogs::{on_dialog, pdf_dialog, pick_and_read_pdfs};
use crate::docs::{edit_bytes, edit_doc};
use crate::state::{run_blocking, App, IpcError};
use crate::windows::{default_target, doc_target};
use annowltate_domain::{DocId, PageEdit, PdfEngine};
use annowltate_watch::path_exists;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub fn doc_page_edit(
    app: AppHandle,
    doc: u64,
    pages: Vec<u32>,
    edit: PageEdit,
) -> Result<(), IpcError> {
    edit_doc(&app, doc, |engine| {
        for page in &pages {
            engine.edit_page(DocId(doc), *page, edit)?;
        }
        Ok(!pages.is_empty())
    })
}

#[tauri::command]
pub fn doc_pages_delete(app: AppHandle, doc: u64, pages: Vec<u32>) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::rebuild(b, |n| (0..n).filter(|p| !pages.contains(p)).collect())
    })
}

#[tauri::command]
pub fn doc_pages_move(app: AppHandle, doc: u64, pages: Vec<u32>, to: u32) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::rebuild(b, |n| annowltate_pdf::moved_order(n, &pages, to))
    })
}

#[tauri::command]
pub fn doc_pages_insert_blank(app: AppHandle, doc: u64, at: u32) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| annowltate_pdf::insert(b, at, None))
}

#[tauri::command]
pub async fn doc_pages_insert_files(app: AppHandle, doc: u64, at: u32) -> Result<bool, IpcError> {
    let Some(files) = pick_and_read_pdfs(&app).await? else {
        return Ok(false);
    };
    run_blocking(move || {
        edit_bytes(&app, doc, |b| {
            let mut at = at;
            let mut out = b.to_vec();
            for f in &files {
                let added = annowltate_pdf::page_count(f)?;
                out = annowltate_pdf::insert(&out, at, Some((f, &[])))?;
                at = at.saturating_add(added);
            }
            Ok(out)
        })?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub async fn files_merge(app: AppHandle) -> Result<bool, IpcError> {
    let Some(files) = pick_and_read_pdfs(&app).await? else {
        return Ok(false);
    };
    let Some(target) = on_dialog(&app, |a| pdf_dialog(&a).blocking_save_file())
        .await?
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(false);
    };
    run_blocking(move || {
        let refs: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
        let out = annowltate_pdf::merge(&refs)?;
        let win = default_target(&app);
        save_and_open(&app, target, &out, &win)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub async fn doc_pages_extract(
    app: AppHandle,
    doc: u64,
    pages: Vec<u32>,
) -> Result<bool, IpcError> {
    let picked = on_dialog(&app, |a| pdf_dialog(&a).blocking_save_file()).await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    run_blocking(move || {
        let id = DocId(doc);
        let bytes = app.state::<App>().engine.save(id)?;
        let out = annowltate_pdf::rebuild(&bytes, |_| pages)?;
        let target = doc_target(&app, id);
        save_and_open(&app, path, &out, &target)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub async fn doc_pages_split(
    app: AppHandle,
    doc: u64,
    groups: Vec<Vec<u32>>,
) -> Result<bool, IpcError> {
    let Some(dir) = on_dialog(&app, |a| a.dialog().file().blocking_pick_folder())
        .await?
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(false);
    };
    run_blocking(move || {
        let id = DocId(doc);
        let state = app.state::<App>();
        let stem = state.doc_stem(id).unwrap_or_default();
        let bytes = state.engine.save(id)?;
        let width = groups.len().to_string().len();
        let parts = annowltate_pdf::split(&bytes, &groups)?
            .into_iter()
            .enumerate()
            .map(|(i, out)| (dir.join(format!("{stem}-{:0width$}.pdf", i + 1)), out))
            .collect::<Vec<_>>();
        if parts.iter().any(|(p, _)| path_exists(p)) {
            return Err(IpcError {
                code: "file.exists",
                detail: dir.to_string_lossy().into_owned(),
            });
        }
        for (path, out) in parts {
            authorize(&app, &path);
            write_new(&app, &path, &out)?;
        }
        Ok(true)
    })
    .await
}
