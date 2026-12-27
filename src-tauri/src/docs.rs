use crate::auth::{authorize, file_name, require_authorized, save_and_open, write_file};
use crate::dialogs::{ask_three_way, on_dialog, pdf_dialog};
use crate::edits::Edits;
use crate::state::{lock_or_recover, run_blocking, App, DocEntry, IpcError};
use crate::windows::{default_target, doc_target, open_target, owner_of, set_owner};
use annowltate_domain::{DocId, DocInfo, DomainError, PdfEngine, SourceFiles};
use annowltate_pdf::PdfiumEngine;
use annowltate_watch::{FileWatch, FsSource};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime};

static EARLY_OPENS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub(crate) fn take_early_opens() -> Vec<PathBuf> {
    std::mem::take(&mut *lock_or_recover(&EARLY_OPENS))
}

/// Opens the path now when the frontend is ready, otherwise keeps it for `app_ready`.
pub(crate) fn open_or_queue<R: Runtime>(app: &AppHandle<R>, path: PathBuf) {
    let mut early = lock_or_recover(&EARLY_OPENS);
    let Some(state) = app.try_state::<App>() else {
        early.push(path);
        return;
    };
    drop(early);
    let mut startup = lock_or_recover(&state.startup);
    if state.ready.load(Ordering::SeqCst) {
        drop(startup);
        let _ = open_path(app, path);
    } else {
        startup.push(path);
    }
}

/// Only entry for paths: native dialog, CLI argument, drag and drop. The WebView never sends a path.
/// A failed open is reported as an event, so no caller has to handle the error.
pub(crate) fn open_path<R: Runtime>(app: &AppHandle<R>, path: PathBuf) -> Result<DocId, IpcError> {
    let target = default_target(app);
    open_path_in(app, path, &target)
}

pub(crate) fn open_path_in<R: Runtime>(
    app: &AppHandle<R>,
    path: PathBuf,
    window: &str,
) -> Result<DocId, IpcError> {
    let path = annowltate_watch::existing_file(&path).unwrap_or(path);
    authorize(app, &path);
    let state = app.state::<App>();
    let _opening = lock_or_recover(&state.opening);
    match state.doc_by_path(&path) {
        Some(id) => {
            let _ = app.emit("doc:focus", serde_json::json!({ "doc": id.0 }));
            Ok(id)
        }
        None => open_new(app, path, window),
    }
}

pub(crate) fn open_new<R: Runtime>(
    app: &AppHandle<R>,
    path: PathBuf,
    window: &str,
) -> Result<DocId, IpcError> {
    let id = app.state::<App>().new_doc_id();
    set_owner(app, id, window);
    match open_doc(app, id, &path, None) {
        Ok(()) => Ok(id),
        Err(e) => {
            report_open(app, id, path, e.clone());
            Err(e)
        }
    }
}

pub(crate) fn report_open<R: Runtime>(app: &AppHandle<R>, id: DocId, path: PathBuf, e: IpcError) {
    let owner = owner_of(app, id);
    if e.code == DomainError::PasswordRequired.code() {
        app.state::<App>()
            .registry()
            .locked
            .insert(id, path.clone());
        let _ = app.emit_to(
            owner.as_str(),
            "doc:password_required",
            serde_json::json!({ "doc": id.0, "name": file_name(&path) }),
        );
    } else {
        app.state::<App>().registry().owners.remove(&id);
        let _ = app.emit_to(
            owner.as_str(),
            "doc:open_failed",
            serde_json::json!({ "name": file_name(&path), "code": e.code }),
        );
    }
}

pub(crate) fn open_doc<R: Runtime>(
    app: &AppHandle<R>,
    id: DocId,
    path: &Path,
    password: Option<&str>,
) -> Result<(), IpcError> {
    require_authorized(app, path)?;
    let state = app.state::<App>();
    let bytes: Arc<[u8]> = FsSource.read_all(path)?.into();
    let name = file_name(path);
    let info = state
        .engine
        .open_with_password(id, 0, &name, Arc::clone(&bytes), password)?;

    let path_key = path.to_string_lossy().into_owned();
    let settle = state.save_settings_best_effort(|s| {
        s.touch(&path_key);
        s.settle()
    });
    let handle = app.clone();
    let watch = FileWatch::start(
        path.to_path_buf(),
        &bytes,
        Duration::from_millis(settle),
        move |new_bytes| {
            let state = handle.state::<App>();
            let dirty = {
                let mut reg = state.registry();
                if reg.edits.get(&id).is_some_and(Edits::dirty) {
                    true
                } else {
                    reg.edits.remove(&id);
                    false
                }
            };
            if dirty {
                let _ = handle.emit("doc:conflict", serde_json::json!({ "doc": id.0 }));
                return;
            }
            reload(&handle, id, new_bytes);
        },
    )
    .map_err(|e| IpcError {
        code: "file.watch_failed",
        detail: e.to_string(),
    })?;
    state.registry().docs.insert(
        id,
        DocEntry {
            rev: 0,
            name,
            path: path_key.into(),
            password: password.map(str::to_owned),
            watch: Arc::new(watch),
        },
    );
    let _ = app.emit_to(owner_of(app, id).as_str(), "doc:opened", info);
    Ok(())
}

/// REQ-VIW-70
#[tauri::command]
pub fn doc_unlock(app: AppHandle, doc: u64, password: String) -> Result<(), IpcError> {
    let id = DocId(doc);
    let state = app.state::<App>();
    let path = state
        .registry()
        .locked
        .remove(&id)
        .ok_or(DomainError::UnknownDoc)?;
    match open_doc(&app, id, &path, Some(&password)) {
        Err(e) if e.code == DomainError::PasswordRequired.code() => {
            state.registry().locked.insert(id, path);
            Err(e)
        }
        Err(e) => {
            report_open(&app, id, path, e);
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

#[tauri::command]
pub fn doc_live_set(app: AppHandle, doc: u64, on: bool) -> Result<(), IpcError> {
    let watch = app
        .state::<App>()
        .doc_watch(DocId(doc))
        .ok_or(DomainError::UnknownDoc)?;
    watch.set_live(on);
    Ok(())
}

#[tauri::command]
pub fn doc_reload_disk(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    let id = DocId(doc);
    let state = app.state::<App>();
    let (path, watch) = {
        let reg = state.registry();
        let entry = reg.docs.get(&id).ok_or(DomainError::UnknownDoc)?;
        (entry.path.clone(), entry.watch.clone())
    };
    let bytes = FsSource.read_all(&path)?;
    if !annowltate_watch::looks_like_pdf(&bytes) {
        return Err(DomainError::FileUnreadable("not a complete PDF".into()).into());
    }
    watch.mark_own_write(&bytes);
    state.registry().edits.remove(&id);
    reload(&app, id, bytes);
    emit_dirty(&app, id);
    Ok(())
}

pub(crate) fn reopen<R: Runtime>(
    app: &AppHandle<R>,
    id: DocId,
    bytes: Vec<u8>,
) -> Result<DocInfo, DomainError> {
    let state = app.state::<App>();
    let (rev, name, password) = {
        let reg = state.registry();
        match reg.docs.get(&id) {
            Some(e) => (e.rev + 1, e.name.clone(), e.password.clone()),
            None => return Err(DomainError::UnknownDoc),
        }
    };
    let info =
        state
            .engine
            .open_with_password(id, rev, &name, bytes.into(), password.as_deref())?;
    if let Some(e) = state.registry().docs.get_mut(&id) {
        e.rev = rev;
    }
    Ok(info)
}

pub(crate) fn reload<R: Runtime>(app: &AppHandle<R>, id: DocId, bytes: Vec<u8>) {
    match reopen(app, id, bytes) {
        Ok(info) => {
            let _ = app.emit("doc:reloaded", info);
        }
        Err(DomainError::UnknownDoc) => {}
        Err(e) => {
            let _ = app.emit(
                "doc:reload_failed",
                serde_json::json!({ "doc": id.0, "code": e.code() }),
            );
        }
    }
}

/// REQ-VIW-10
#[tauri::command]
pub async fn doc_open(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), IpcError> {
    let picked = on_dialog(&app, |a| pdf_dialog(&a).blocking_pick_file()).await?;
    match picked.and_then(|p| p.into_path().ok()) {
        Some(path) => open_path_in(&app, path, open_target(window.label())).map(|_| ()),
        None => Ok(()),
    }
}

pub(crate) fn emit_dirty<R: Runtime>(app: &AppHandle<R>, id: DocId) {
    let dirty = app.state::<App>().is_dirty(id);
    let _ = app.emit(
        "doc:dirty",
        serde_json::json!({ "doc": id.0, "dirty": dirty }),
    );
}

/// REQ-ANN-190, REQ-FRM-180, REQ-PGE-140
fn step(app: &AppHandle, doc: u64, undo: bool) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let id = DocId(doc);
    let current = state.engine.save(id)?;
    let next = {
        let mut reg = state.registry();
        let edits = reg.edits.entry(id).or_default();
        if undo {
            edits.undo(current)
        } else {
            edits.redo(current)
        }
    };
    if let Some(bytes) = next {
        reload(app, id, bytes);
        emit_dirty(app, id);
    }
    Ok(())
}

#[tauri::command]
pub fn doc_undo(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    step(&app, doc, true)
}

#[tauri::command]
pub fn doc_redo(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    step(&app, doc, false)
}

pub(crate) fn saved_bytes(
    engine: &PdfiumEngine,
    id: DocId,
    source: &Path,
    full_rewrite: bool,
) -> Result<Vec<u8>, IpcError> {
    let edited = engine.save(id)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let edited = annowltate_pdf::touch_mod_date(&edited, now).unwrap_or(edited);
    if full_rewrite {
        return Ok(edited);
    }
    let base = FsSource.read_all(source)?;
    Ok(annowltate_pdf::append_update(&base, &edited)?)
}

/// REQ-PLT-70
pub(crate) fn save_doc(app: &AppHandle, id: DocId) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let (path, full) = {
        let reg = state.registry();
        let path = reg
            .docs
            .get(&id)
            .map(|e| e.path.clone())
            .ok_or(DomainError::UnknownDoc)?;
        let full = reg.full_rewrite.contains(&id);
        (path, full)
    };
    let bytes = saved_bytes(&state.engine, id, &path, full)?;
    write_file(app, id, &path, &bytes)?;
    {
        let mut reg = state.registry();
        reg.full_rewrite.remove(&id);
        reg.edits.entry(id).or_default().mark_saved();
    }
    emit_dirty(app, id);
    Ok(())
}

#[tauri::command]
pub async fn doc_save(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    run_blocking(move || save_doc(&app, DocId(doc))).await
}

/// REQ-PLT-80
#[tauri::command]
pub async fn doc_save_as(
    app: AppHandle,
    doc: u64,
    suffix: Option<String>,
) -> Result<bool, IpcError> {
    let id = DocId(doc);
    let name = suffix.and_then(|suffix| {
        app.state::<App>()
            .doc_stem(id)
            .map(|stem| format!("{stem}{suffix}.pdf"))
    });
    let picked = on_dialog(&app, move |a| {
        let dialog = pdf_dialog(&a);
        match name {
            Some(name) => dialog.set_file_name(name),
            None => dialog,
        }
        .blocking_save_file()
    })
    .await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    run_blocking(move || {
        let state = app.state::<App>();
        let (source, full) = {
            let reg = state.registry();
            let source = reg
                .docs
                .get(&id)
                .map(|e| e.path.clone())
                .ok_or(DomainError::UnknownDoc)?;
            let full = reg.full_rewrite.contains(&id);
            (source, full)
        };
        let bytes = saved_bytes(&state.engine, id, &source, full)?;
        let target = doc_target(&app, id);
        save_and_open(&app, path, &bytes, &target)?;
        discard_doc(&app, id);
        Ok(true)
    })
    .await
}

pub(crate) fn discard_doc<R: Runtime>(app: &AppHandle<R>, id: DocId) {
    let state = app.state::<App>();
    if let Some(path) = state.registry().discard(id) {
        lock_or_recover(&state.closed).push(path);
    }
    state.engine.close(id);
}

#[tauri::command]
pub async fn doc_close(
    app: AppHandle,
    doc: u64,
    message: String,
    labels: [String; 3],
) -> Result<bool, IpcError> {
    let id = DocId(doc);
    if app.state::<App>().is_dirty(id) {
        match ask_three_way(&app, message, labels).await? {
            Some(0) => {
                let worker = app.clone();
                run_blocking(move || save_doc(&worker, id)).await?;
            }
            Some(1) => {}
            _ => return Ok(false),
        }
    }
    discard_doc(&app, id);
    Ok(true)
}

pub(crate) fn commit(app: &AppHandle, id: DocId, before: Vec<u8>, bytes: Vec<u8>) {
    app.state::<App>()
        .registry()
        .edits
        .entry(id)
        .or_default()
        .record(before);
    reload(app, id, bytes);
    emit_dirty(app, id);
}

pub(crate) fn edit_doc(
    app: &AppHandle,
    doc: u64,
    change: impl FnOnce(&PdfiumEngine) -> Result<bool, DomainError>,
) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let id = DocId(doc);
    let before = state.engine.save(id)?;
    if !change(&state.engine)? {
        return Ok(());
    }
    let bytes = state.engine.save(id)?;
    commit(app, id, before, bytes);
    Ok(())
}

pub(crate) fn edit_bytes_opt(
    app: &AppHandle,
    doc: u64,
    change: impl FnOnce(&[u8]) -> Result<Option<Vec<u8>>, DomainError>,
) -> Result<(), IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    if let Some(bytes) = change(&before)? {
        commit(app, id, before, bytes);
    }
    Ok(())
}

pub(crate) fn edit_bytes(
    app: &AppHandle,
    doc: u64,
    change: impl FnOnce(&[u8]) -> Result<Vec<u8>, DomainError>,
) -> Result<(), IpcError> {
    edit_bytes_opt(app, doc, |b| change(b).map(Some))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::mock_app_with_state;
    use annowltate_domain::PageEdit;

    /// REQ-VIW-35: a file opened before the frontend is ready waits in the startup list.
    #[test]
    fn open_before_frontend_ready_is_queued() {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(dir.path());
        open_or_queue(app.handle(), PathBuf::from("/a/first.pdf"));
        open_or_queue(app.handle(), PathBuf::from("/a/second.pdf"));
        assert_eq!(
            *lock_or_recover(&app.state::<App>().startup),
            [
                PathBuf::from("/a/first.pdf"),
                PathBuf::from("/a/second.pdf")
            ]
        );
    }

    /// REQ-VIW-35: a file opened before the app state exists is kept for setup.
    #[test]
    fn open_before_state_is_kept_for_setup() {
        let app = tauri::test::mock_app();
        let path = PathBuf::from("/a/early.pdf");
        open_or_queue(app.handle(), path.clone());
        let mut early = lock_or_recover(&EARLY_OPENS);
        assert!(early.contains(&path));
        early.retain(|p| p != &path);
    }

    /// REQ-TAB-210
    #[test]
    fn same_path_in_two_tabs_uses_one_document_and_one_watcher() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        annowltate_watch::atomic_write(&path, include_bytes!("../../fixtures/multipage.pdf"))
            .unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        let first = open_path(&handle, path.clone()).unwrap();
        let second = open_path(&handle, path.clone()).unwrap();
        assert_eq!(first, second);
        assert_eq!(handle.state::<App>().registry().docs.len(), 1);
    }

    /// REQ-TAB-210
    #[test]
    fn concurrent_opens_of_one_path_create_one_document_and_one_watcher() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        annowltate_watch::atomic_write(&path, include_bytes!("../../fixtures/multipage.pdf"))
            .unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let (h, p) = (handle.clone(), path.clone());
                std::thread::spawn(move || open_path(&h, p).unwrap())
            })
            .collect();
        let ids: Vec<DocId> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        assert!(ids.windows(2).all(|w| w[0] == w[1]), "{ids:?}");
        assert_eq!(handle.state::<App>().registry().docs.len(), 1);
    }

    #[test]
    fn failed_non_password_open_cleans_up_owners_and_discard_cleans_all_maps() {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        let missing = dir.path().join("missing.pdf");
        assert!(open_path(&handle, missing).is_err());
        assert!(handle.state::<App>().registry().owners.is_empty());

        let id = DocId(42);
        let state = handle.state::<App>();
        {
            let mut reg = state.registry();
            reg.locked.insert(id, dir.path().join("locked.pdf"));
            reg.handed_off.insert(id);
            reg.owners.insert(id, "win-1".into());
            reg.full_rewrite.insert(id);
        }
        discard_doc(&handle, id);
        let reg = state.registry();
        assert!(!reg.locked.contains_key(&id));
        assert!(!reg.handed_off.contains(&id));
        assert!(!reg.owners.contains_key(&id));
        assert!(!reg.full_rewrite.contains(&id));
    }

    /// REQ-NFR-70: edits and the save bytes leave the source untouched until the explicit write.
    #[test]
    fn source_changes_only_on_explicit_save() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("multipage.pdf");
        let original = include_bytes!("../../fixtures/multipage.pdf").to_vec();
        annowltate_watch::atomic_write(&src, &original).unwrap();
        let engine = PdfiumEngine::new(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/pdfium/current"),
        )
        .unwrap();
        let id = DocId(1);
        engine
            .open_with_password(id, 0, "multipage.pdf", original.clone().into(), None)
            .unwrap();
        engine.edit_page(id, 0, PageEdit::RotateCw).unwrap();
        assert_eq!(FsSource.read_all(&src).unwrap(), original);
        let saved = saved_bytes(&engine, id, &src, false).unwrap();
        assert_eq!(FsSource.read_all(&src).unwrap(), original);
        annowltate_watch::atomic_write(&src, &saved).unwrap();
        assert_ne!(FsSource.read_all(&src).unwrap(), original);
    }

    /// REQ-PGE-290: after a redaction the save does not build on the earlier revision on disk.
    #[test]
    fn full_rewrite_save_does_not_use_the_source_revision() {
        let original = include_bytes!("../../fixtures/multipage.pdf").to_vec();
        let engine = PdfiumEngine::new(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/pdfium/current"),
        )
        .unwrap();
        let id = DocId(1);
        engine
            .open_with_password(id, 0, "multipage.pdf", original.into(), None)
            .unwrap();
        let gone = Path::new("/nonexistent/multipage.pdf");
        assert!(saved_bytes(&engine, id, gone, false).is_err());
        let saved = saved_bytes(&engine, id, gone, true).unwrap();
        assert!(saved.starts_with(b"%PDF-"));
    }
}
