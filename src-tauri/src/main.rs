#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use annowltate_domain::{
    Bitmap, DocId, DocInfo, DomainError, MarkupKind, PageEdit, PdfEngine, Session, SessionGroup,
    SessionStart, SessionTab, Settings, SettingsStore, SourceFiles, TextSpan, TextUnit, TextWord,
};
use annowltate_pdf::PdfiumEngine;
use annowltate_watch::{path_exists, FileWatch, FsSource, JsonSettings};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, Runtime, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};

mod edits;
mod menu;
use edits::Edits;
mod ocr_components;
mod synctex;

struct DocEntry {
    rev: u32,
    name: String,
    path: PathBuf,
    password: Option<String>,
    watch: Arc<FileWatch>,
}

struct App {
    engine: Arc<PdfiumEngine>,
    docs: Mutex<HashMap<DocId, DocEntry>>,
    locked: Mutex<HashMap<DocId, PathBuf>>,
    deferred: Mutex<HashMap<DocId, PathBuf>>,
    next_id: AtomicU64,
    startup: Mutex<Vec<PathBuf>>,
    ready: AtomicBool,
    synctex_forward: Mutex<Option<synctex::ForwardRequest>>,
    settings: Mutex<Settings>,
    closed: Mutex<Vec<PathBuf>>,
    authorized: Mutex<HashSet<PathBuf>>,
    edits: Mutex<HashMap<DocId, Edits>>,
    full_rewrite: Mutex<HashSet<DocId>>,
    own_writes: Mutex<HashMap<DocId, u64>>,
    handed_off: Mutex<HashSet<DocId>>,
    owners: Mutex<HashMap<DocId, String>>,
    last_active: Mutex<String>,
    opening: Mutex<()>,
    store: JsonSettings,
    ocr_cancel: AtomicBool,
}

#[derive(Serialize, Clone, Debug)]
struct IpcError {
    code: &'static str,
    detail: String,
}

impl From<DomainError> for IpcError {
    fn from(e: DomainError) -> Self {
        IpcError {
            code: e.code(),
            detail: format!("{e:?}"),
        }
    }
}

fn pdfium_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    if let Ok(dir) = std::env::var("ANNOWLTATE_PDFIUM_DIR") {
        return dir.into();
    }
    let bundled = app.path().resource_dir().map(|d| d.join("pdfium"));
    match bundled {
        Ok(d) if path_exists(&d) => d,
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/pdfium/current"),
    }
}

fn tesseract(app: &AppHandle) -> Result<annowltate_ocr::TesseractCli, DomainError> {
    annowltate_ocr::TesseractCli::installed(&ocr_components::root(app)?)
}

const OCR_SCALE: f32 = 300.0 / 72.0;

#[derive(Serialize, Clone)]
struct OcrProgress {
    doc: u64,
    done: usize,
    total: usize,
}

#[tauri::command]
fn ocr_cancel(app: AppHandle) {
    app.state::<App>().ocr_cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
fn ocr_languages(app: AppHandle) -> Vec<String> {
    tesseract(&app).map(|t| t.languages()).unwrap_or_default()
}

#[tauri::command]
async fn doc_ocr(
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
    let layers = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<_>, DomainError> {
        let state = worker.state::<App>();
        let ocr = tesseract(&worker)?;
        annowltate_ocr::check_languages(&langs, &ocr.languages())?;
        annowltate_ocr::recognize_pages(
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
                ocr.recognize_cancellable(
                    &state.engine.render(DocId(doc), page, OCR_SCALE)?,
                    &langs,
                    &|| state.ocr_cancel.load(Ordering::Relaxed),
                )
            },
            |done, total| {
                let _ = worker.emit("ocr:progress", OcrProgress { doc, done, total });
            },
        )
    })
    .await
    .map_err(|e| DomainError::PdfInvalid(e.to_string()))??;
    if layers.is_empty() {
        return Ok(0);
    }
    edit_bytes(&app, doc, |b| {
        let mut current = b.to_vec();
        for (page, words) in &layers {
            current = annowltate_pdf::add_text_layer(&current, *page, words, OCR_SCALE)?;
        }
        Ok(current)
    })?;
    Ok(layers.len())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// REQ-VIW-30
fn startup_path(args: &[String]) -> Option<PathBuf> {
    args.get(1)
        .filter(|a| a.as_str() != "--synctex-forward")
        .map(PathBuf::from)
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
fn opened_pdfs(urls: &[tauri::Url]) -> Vec<PathBuf> {
    urls.iter()
        .filter_map(|u| u.to_file_path().ok())
        .filter(|p| is_pdf(p))
        .collect()
}

static EARLY_OPENS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Opens the path now when the frontend is ready, otherwise keeps it for `app_ready`.
fn open_or_queue<R: Runtime>(app: &AppHandle<R>, path: PathBuf) {
    let mut early = EARLY_OPENS.lock().unwrap();
    let Some(state) = app.try_state::<App>() else {
        early.push(path);
        return;
    };
    drop(early);
    let mut startup = state.startup.lock().unwrap();
    if state.ready.load(Ordering::SeqCst) {
        drop(startup);
        let _ = open_path(app, path);
    } else {
        startup.push(path);
    }
}

/// REQ-NFR-120: a path is usable when the user picked it this session, or it is a recent-files entry or a saved session tab.
fn is_authorized(session: &HashSet<PathBuf>, settings: &Settings, path: &Path) -> bool {
    session.contains(path)
        || settings.recent.iter().any(|r| Path::new(&r.path) == path)
        || settings
            .session
            .tabs
            .iter()
            .chain(&settings.last_session.tabs)
            .chain(settings.saved_groups.iter().flat_map(|g| &g.tabs))
            .any(|t| Path::new(&t.path) == path)
}

fn authorize<R: Runtime>(app: &AppHandle<R>, path: &Path) {
    app.state::<App>()
        .authorized
        .lock()
        .unwrap()
        .insert(path.to_path_buf());
}

fn require_authorized<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let session = state.authorized.lock().unwrap();
    let settings = state.settings.lock().unwrap();
    if is_authorized(&session, &settings, path) {
        Ok(())
    } else {
        Err(DomainError::PathNotAuthorized.into())
    }
}

/// Only entry for paths: native dialog, CLI argument, drag and drop. The WebView never sends a path.
/// A failed open is reported as an event, so no caller has to handle the error.
fn open_path<R: Runtime>(app: &AppHandle<R>, path: PathBuf) -> Result<DocId, IpcError> {
    let target = default_target(app);
    open_path_in(app, path, &target)
}

fn open_path_in<R: Runtime>(
    app: &AppHandle<R>,
    path: PathBuf,
    window: &str,
) -> Result<DocId, IpcError> {
    let path = annowltate_watch::existing_file(&path).unwrap_or(path);
    authorize(app, &path);
    let state = app.state::<App>();
    let _opening = state.opening.lock().unwrap();
    let open = doc_for_path(
        app.state::<App>()
            .docs
            .lock()
            .unwrap()
            .iter()
            .map(|(id, e)| (*id, e.path.as_path())),
        &path,
    );
    match open {
        Some(id) => {
            let _ = app.emit("doc:focus", serde_json::json!({ "doc": id.0 }));
            Ok(id)
        }
        None => open_new(app, path, window),
    }
}

const MAIN: &str = "main";
const WINDOW_PREFIX: &str = "win-";

fn is_secondary(label: &str) -> bool {
    label.starts_with(WINDOW_PREFIX)
}

/// REQ-VIW-311: a window with a tab bar. A detached document window is not one.
fn open_target(label: &str) -> &str {
    if detached_doc(label).is_some() {
        MAIN
    } else {
        label
    }
}

fn default_target<R: Runtime>(app: &AppHandle<R>) -> String {
    let last = app.state::<App>().last_active.lock().unwrap().clone();
    if app.get_webview_window(&last).is_some() {
        last
    } else {
        MAIN.to_owned()
    }
}

fn doc_target<R: Runtime>(app: &AppHandle<R>, id: DocId) -> String {
    open_target(&owner_of(app, id)).to_owned()
}

fn set_owner<R: Runtime>(app: &AppHandle<R>, id: DocId, window: &str) {
    app.state::<App>()
        .owners
        .lock()
        .unwrap()
        .insert(id, window.to_owned());
}

fn owner_of<R: Runtime>(app: &AppHandle<R>, id: DocId) -> String {
    app.state::<App>()
        .owners
        .lock()
        .unwrap()
        .get(&id)
        .cloned()
        .unwrap_or_else(|| MAIN.to_owned())
}

fn new_doc_id<R: Runtime>(app: &AppHandle<R>) -> DocId {
    DocId(app.state::<App>().next_id.fetch_add(1, Ordering::Relaxed))
}

fn open_new<R: Runtime>(
    app: &AppHandle<R>,
    path: PathBuf,
    window: &str,
) -> Result<DocId, IpcError> {
    let id = new_doc_id(app);
    set_owner(app, id, window);
    match open_doc(app, id, &path, None) {
        Ok(()) => Ok(id),
        Err(e) => {
            report_open(app, id, path, e.clone());
            Err(e)
        }
    }
}

fn report_open<R: Runtime>(app: &AppHandle<R>, id: DocId, path: PathBuf, e: IpcError) {
    if e.code == DomainError::PasswordRequired.code() {
        app.state::<App>()
            .locked
            .lock()
            .unwrap()
            .insert(id, path.clone());
        let _ = app.emit_to(
            owner_of(app, id).as_str(),
            "doc:password_required",
            serde_json::json!({ "doc": id.0, "name": file_name(&path) }),
        );
    } else {
        let _ = app.emit_to(
            owner_of(app, id).as_str(),
            "doc:open_failed",
            serde_json::json!({ "name": file_name(&path), "code": e.code }),
        );
    }
}

fn open_doc<R: Runtime>(
    app: &AppHandle<R>,
    id: DocId,
    path: &Path,
    password: Option<&str>,
) -> Result<(), IpcError> {
    require_authorized(app, path)?;
    let state = app.state::<App>();
    let bytes = FsSource.read_all(path)?;
    let name = file_name(path);
    let info = state
        .engine
        .open_with_password(id, 0, &name, bytes.clone().into(), password)?;

    let path_key = path.to_string_lossy().into_owned();
    {
        let mut s = state.settings.lock().unwrap();
        s.touch(&path_key);
        let _ = state.store.save(&s);
    }
    let handle = app.clone();
    let watch = FileWatch::start(
        path.to_path_buf(),
        &bytes,
        Duration::from_millis(state.settings.lock().unwrap().settle()),
        move |new_bytes| {
            let state = handle.state::<App>();
            if state.own_writes.lock().unwrap().get(&id) == Some(&fingerprint(&new_bytes)) {
                return;
            }
            let dirty = state
                .edits
                .lock()
                .unwrap()
                .get(&id)
                .is_some_and(Edits::dirty);
            if dirty {
                let _ = handle.emit("doc:conflict", serde_json::json!({ "doc": id.0 }));
                return;
            }
            state.edits.lock().unwrap().remove(&id);
            reload(&handle, id, new_bytes)
        },
    )
    .map_err(|e| IpcError {
        code: "file.watch_failed",
        detail: e.to_string(),
    })?;
    state.docs.lock().unwrap().insert(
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

fn doc_for_path<'a>(
    open: impl IntoIterator<Item = (DocId, &'a Path)>,
    path: &Path,
) -> Option<DocId> {
    open.into_iter().find(|(_, p)| *p == path).map(|(id, _)| id)
}

/// REQ-VIW-70
#[tauri::command]
fn doc_unlock(app: AppHandle, doc: u64, password: String) -> Result<(), IpcError> {
    let id = DocId(doc);
    let path = app
        .state::<App>()
        .locked
        .lock()
        .unwrap()
        .remove(&id)
        .ok_or(DomainError::UnknownDoc)?;
    match open_doc(&app, id, &path, Some(&password)) {
        Err(e) if e.code == DomainError::PasswordRequired.code() => {
            app.state::<App>().locked.lock().unwrap().insert(id, path);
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
fn doc_live_set(app: AppHandle, doc: u64, on: bool) -> Result<(), IpcError> {
    let watch = app
        .state::<App>()
        .docs
        .lock()
        .unwrap()
        .get(&DocId(doc))
        .map(|e| e.watch.clone())
        .ok_or(DomainError::UnknownDoc)?;
    watch.set_live(on);
    Ok(())
}

#[tauri::command]
fn doc_reload_disk(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    let id = DocId(doc);
    let state = app.state::<App>();
    let path = state
        .docs
        .lock()
        .unwrap()
        .get(&id)
        .map(|e| e.path.clone())
        .ok_or(DomainError::UnknownDoc)?;
    let bytes = FsSource.read_all(&path)?;
    if !annowltate_watch::looks_like_pdf(&bytes) {
        return Err(DomainError::FileUnreadable("not a complete PDF".into()).into());
    }
    if let Some(e) = state.docs.lock().unwrap().get(&id) {
        e.watch.mark_own_write(&bytes);
    }
    state.edits.lock().unwrap().remove(&id);
    reload(&app, id, bytes);
    emit_dirty(&app, id);
    Ok(())
}

#[tauri::command]
fn settle_get(app: AppHandle) -> u64 {
    app.state::<App>().settings.lock().unwrap().settle()
}

#[tauri::command]
fn settle_set(app: AppHandle, ms: u64) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let mut settings = state.settings.lock().unwrap();
    settings.set_settle(ms);
    Ok(state.store.save(&settings)?)
}

fn reopen<R: Runtime>(
    app: &AppHandle<R>,
    id: DocId,
    bytes: Vec<u8>,
) -> Result<DocInfo, DomainError> {
    let state = app.state::<App>();
    let (rev, name, password) = match state.docs.lock().unwrap().get(&id) {
        Some(e) => (e.rev + 1, e.name.clone(), e.password.clone()),
        None => return Err(DomainError::UnknownDoc),
    };
    let info =
        state
            .engine
            .open_with_password(id, rev, &name, bytes.into(), password.as_deref())?;
    if let Some(e) = state.docs.lock().unwrap().get_mut(&id) {
        e.rev = rev;
    }
    Ok(info)
}

fn reload<R: Runtime>(app: &AppHandle<R>, id: DocId, bytes: Vec<u8>) {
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
async fn doc_open(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), IpcError> {
    let picked = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || pdf_dialog(&app).blocking_pick_file()
    })
    .await
    .map_err(|e| IpcError {
        code: "dialog.failed",
        detail: e.to_string(),
    })?;
    match picked.and_then(|p| p.into_path().ok()) {
        Some(path) => open_path_in(&app, path, open_target(window.label())).map(|_| ()),
        None => Ok(()),
    }
}

#[tauri::command]
fn app_ready(app: AppHandle) -> Option<SessionRestore> {
    let forward = app.state::<App>().synctex_forward.lock().unwrap().take();
    let forwarded = forward.is_some();
    if let Some(req) = forward {
        synctex::forward_or_notify(&app, req);
    }
    let paths = {
        let state = app.state::<App>();
        let mut startup = state.startup.lock().unwrap();
        state.ready.store(true, Ordering::SeqCst);
        std::mem::take(&mut *startup)
    };
    if !paths.is_empty() {
        for p in paths {
            let _ = open_path(&app, p);
        }
        None
    } else if forwarded {
        None
    } else {
        let (mode, session) = {
            let state = app.state::<App>();
            let settings = state.settings.lock().unwrap();
            (settings.session_start, settings.session.clone())
        };
        match mode {
            SessionStart::Restore => restore_session(&app, session),
            SessionStart::Ask | SessionStart::Empty => None,
        }
    }
}

fn offer_restore(mode: SessionStart, has_last: bool, no_file_open: bool) -> bool {
    mode == SessionStart::Ask && has_last && no_file_open
}

#[tauri::command]
fn session_ask_pending(app: AppHandle) -> bool {
    let (mode, has_last) = {
        let state = app.state::<App>();
        let settings = state.settings.lock().unwrap();
        (
            settings.session_start,
            !settings.last_session.tabs.is_empty(),
        )
    };
    let no_file_open = app.state::<App>().docs.lock().unwrap().is_empty();
    offer_restore(mode, has_last, no_file_open)
}

#[tauri::command]
fn session_restore_last(app: AppHandle) -> Option<SessionRestore> {
    let session = app
        .state::<App>()
        .settings
        .lock()
        .unwrap()
        .last_session
        .clone();
    restore_session(&app, session)
}

fn remember_session(last: &mut Session, now: &Session) {
    if !now.tabs.is_empty() {
        *last = now.clone();
    }
}

fn doc_is_open(app: &AppHandle, path: &Path) -> bool {
    doc_for_path(
        app.state::<App>()
            .docs
            .lock()
            .unwrap()
            .iter()
            .map(|(id, e)| (*id, e.path.as_path())),
        path,
    )
    .is_some()
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum RestoreStatus {
    Open,
    Pending,
    Missing,
}

fn restore_status(
    index: usize,
    active: usize,
    opened: Option<bool>,
    exists: impl Fn() -> bool,
) -> RestoreStatus {
    match (index == active, opened) {
        (true, Some(true)) => RestoreStatus::Open,
        (true, _) => RestoreStatus::Missing,
        (false, _) if exists() => RestoreStatus::Pending,
        _ => RestoreStatus::Missing,
    }
}

#[derive(Serialize)]
struct RestoredTab {
    doc: u64,
    path: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    status: RestoreStatus,
    group: Option<String>,
    pinned: bool,
    page: u32,
    zoom: f32,
}

#[derive(Serialize)]
struct SessionRestore {
    tabs: Vec<RestoredTab>,
    groups: Vec<SessionGroup>,
    active: Option<u64>,
}

fn dedup_session_tabs(
    tabs: Vec<annowltate_domain::SessionTab>,
    active: Option<usize>,
) -> (Vec<annowltate_domain::SessionTab>, Option<usize>) {
    let active_path = active.and_then(|i| tabs.get(i)).map(|t| t.path.clone());
    let mut kept: Vec<annowltate_domain::SessionTab> = Vec::new();
    for t in tabs {
        if !kept.iter().any(|k| k.path == t.path) {
            kept.push(t);
        }
    }
    let active = active_path.and_then(|p| kept.iter().position(|k| k.path == p));
    (kept, active)
}

fn restore_session(app: &AppHandle, session: Session) -> Option<SessionRestore> {
    if session.tabs.is_empty() {
        return None;
    }
    let (tabs, active) = dedup_session_tabs(session.tabs, session.active);
    let n = tabs.len();
    let active = active.unwrap_or(n - 1);
    let mut restored = SessionRestore {
        tabs: Vec::new(),
        groups: session.groups,
        active: None,
    };
    for (i, t) in tabs.iter().enumerate() {
        let path = PathBuf::from(&t.path);
        if i != active && doc_is_open(app, &path) {
            continue;
        }
        let (id, opened) = if i == active {
            match open_path(app, path.clone()) {
                Ok(id) => (id, Some(true)),
                Err(_) => (new_doc_id(app), Some(false)),
            }
        } else {
            (new_doc_id(app), None)
        };
        let status = restore_status(i, active, opened, || {
            annowltate_watch::existing_file(&path).is_some()
        });
        if status != RestoreStatus::Open {
            app.state::<App>()
                .deferred
                .lock()
                .unwrap()
                .insert(id, path.clone());
        }
        if i == active {
            restored.active = Some(id.0);
        }
        restored.tabs.push(RestoredTab {
            doc: id.0,
            path: t.path.clone(),
            title: file_name(&path),
            name: t.name.clone(),
            status,
            group: t.group.clone(),
            pinned: t.pinned,
            page: t.page,
            zoom: t.zoom,
        });
    }
    Some(restored)
}

#[tauri::command]
fn tab_load(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    let id = DocId(doc);
    let state = app.state::<App>();
    let path = state
        .deferred
        .lock()
        .unwrap()
        .get(&id)
        .cloned()
        .ok_or(DomainError::UnknownDoc)?;
    load_deferred(&app, id, path)
}

fn load_deferred(app: &AppHandle, id: DocId, path: PathBuf) -> Result<(), IpcError> {
    let state = app.state::<App>();
    match open_doc(app, id, &path, None) {
        Ok(()) => {
            state.deferred.lock().unwrap().remove(&id);
            Ok(())
        }
        Err(e) if e.code == DomainError::PasswordRequired.code() => {
            state.deferred.lock().unwrap().remove(&id);
            report_open(app, id, path, e);
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[tauri::command]
async fn tab_relocate(app: AppHandle, doc: u64) -> Result<bool, IpcError> {
    let id = DocId(doc);
    if !app
        .state::<App>()
        .deferred
        .lock()
        .unwrap()
        .contains_key(&id)
    {
        return Err(DomainError::UnknownDoc.into());
    }
    let picked = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || pdf_dialog(&app).blocking_pick_file()
    })
    .await
    .map_err(|e| IpcError {
        code: "dialog.failed",
        detail: e.to_string(),
    })?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    let path = annowltate_watch::existing_file(&path).unwrap_or(path);
    authorize(&app, &path);
    let state = app.state::<App>();
    let _opening = state.opening.lock().unwrap();
    let open = doc_for_path(
        app.state::<App>()
            .docs
            .lock()
            .unwrap()
            .iter()
            .map(|(i, e)| (*i, e.path.as_path())),
        &path,
    );
    if let Some(other) = open {
        let _ = app.emit("doc:focus", serde_json::json!({ "doc": other.0 }));
        return Ok(false);
    }
    load_deferred(&app, id, path).map(|()| true)
}

const DETACHED_PREFIX: &str = "doc-";
const TAB_NAME_MAX: usize = 200;

fn detached_label(id: DocId) -> String {
    format!("{DETACHED_PREFIX}{}", id.0)
}

fn detached_doc(label: &str) -> Option<DocId> {
    label.strip_prefix(DETACHED_PREFIX)?.parse().ok().map(DocId)
}

fn detach_window<R: Runtime>(app: &AppHandle<R>, id: DocId) -> Result<(), IpcError> {
    if !app.state::<App>().docs.lock().unwrap().contains_key(&id) {
        return Err(DomainError::UnknownDoc.into());
    }
    set_owner(app, id, &detached_label(id));
    tauri::WebviewWindowBuilder::new(
        app,
        detached_label(id),
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("annowltate")
    .inner_size(1100.0, 800.0)
    .build()
    .map_err(|e| IpcError {
        code: "window.failed",
        detail: e.to_string(),
    })?;
    Ok(())
}

/// REQ-VIW-311
#[tauri::command]
async fn window_new(app: AppHandle) -> Result<(), IpcError> {
    let n = app.state::<App>().next_id.fetch_add(1, Ordering::Relaxed);
    tauri::WebviewWindowBuilder::new(
        &app,
        format!("{WINDOW_PREFIX}{n}"),
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("annowltate")
    .inner_size(1100.0, 800.0)
    .build()
    .map(|_| ())
    .map_err(|e| IpcError {
        code: "window.failed",
        detail: e.to_string(),
    })
}

#[tauri::command]
async fn tab_detach(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    detach_window(&app, DocId(doc))
}

/// REQ-TAB-140
fn move_to_main<R: Runtime>(app: &AppHandle<R>, source: &str, id: DocId) -> Result<(), IpcError> {
    let failed = |detail: &str| IpcError {
        code: "window.failed",
        detail: detail.into(),
    };
    if detached_doc(source) != Some(id)
        || !app.state::<App>().docs.lock().unwrap().contains_key(&id)
    {
        return Err(DomainError::UnknownDoc.into());
    }
    let (Some(window), Some(_)) = (
        app.get_webview_window(source),
        app.get_webview_window("main"),
    ) else {
        return Err(failed("main window missing"));
    };
    app.state::<App>().handed_off.lock().unwrap().insert(id);
    set_owner(app, id, MAIN);
    let _ = app.emit_to("main", "tab:incoming", id.0);
    if let Err(e) = window.destroy() {
        app.state::<App>().handed_off.lock().unwrap().remove(&id);
        return Err(failed(&e.to_string()));
    }
    Ok(())
}

#[tauri::command]
fn tab_move(window: tauri::WebviewWindow, app: AppHandle, doc: u64) -> Result<(), IpcError> {
    move_to_main(&app, window.label(), DocId(doc))
}

fn adopt<R: Runtime>(app: &AppHandle<R>, id: DocId) -> Result<DocInfo, IpcError> {
    let bytes = app.state::<App>().engine.save(id)?;
    let info = reopen(app, id, bytes)?;
    emit_dirty(app, id);
    Ok(info)
}

#[tauri::command]
fn tab_adopt(app: AppHandle, doc: u64) -> Result<DocInfo, IpcError> {
    adopt(&app, DocId(doc))
}

fn docs_of<R: Runtime>(app: &AppHandle<R>, window: &str) -> Vec<DocId> {
    app.state::<App>()
        .owners
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, w)| w.as_str() == window)
        .map(|(id, _)| *id)
        .collect()
}

fn has_unsaved_in<R: Runtime>(app: &AppHandle<R>, window: &str) -> bool {
    let state = app.state::<App>();
    let edits = state.edits.lock().unwrap();
    docs_of(app, window)
        .iter()
        .any(|id| edits.get(id).is_some_and(Edits::dirty))
}

fn has_unsaved<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<App>()
        .edits
        .lock()
        .unwrap()
        .values()
        .any(Edits::dirty)
}

#[derive(Deserialize)]
struct SessionTabIn {
    doc: u64,
    group: Option<String>,
    pinned: bool,
    page: u32,
    zoom: f32,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct SessionIn {
    tabs: Vec<SessionTabIn>,
    groups: Vec<SessionGroup>,
    active: Option<u64>,
}

fn session_from(
    docs: &HashMap<DocId, DocEntry>,
    deferred: &HashMap<DocId, PathBuf>,
    settings: &mut Settings,
    session: SessionIn,
) -> Session {
    let mut tabs = Vec::new();
    let mut active = None;
    for t in session.tabs {
        let id = DocId(t.doc);
        let path = match docs.get(&id) {
            Some(entry) => entry.path.clone(),
            None => match deferred.get(&id) {
                Some(p) => p.clone(),
                None => continue,
            },
        };
        let path = path.to_string_lossy().into_owned();
        let zoom = t.zoom.clamp(0.05, 16.0);
        let name = t
            .name
            .map(|n| n.trim().chars().take(TAB_NAME_MAX).collect::<String>())
            .filter(|n| !n.is_empty());
        settings.set_view(&path, t.page, zoom);
        if session.active == Some(t.doc) {
            active = Some(tabs.len());
        }
        tabs.push(SessionTab {
            path,
            group: t.group,
            pinned: t.pinned,
            page: t.page,
            zoom,
            name,
        });
    }
    Session {
        tabs,
        groups: session.groups,
        active,
    }
}

#[tauri::command]
fn session_save(app: AppHandle, session: SessionIn) {
    let state = app.state::<App>();
    let docs = state.docs.lock().unwrap();
    let deferred = state.deferred.lock().unwrap();
    let mut settings = state.settings.lock().unwrap();
    settings.session = session_from(&docs, &deferred, &mut settings, session);
    let current = settings.session.clone();
    remember_session(&mut settings.last_session, &current);
    let _ = state.store.save(&settings);
}

/// REQ-TAB-114
fn store_saved_group(list: &mut Vec<Session>, group: Session) {
    let Some(id) = group.groups.first().map(|g| g.id.clone()) else {
        return;
    };
    if group.tabs.is_empty() {
        return;
    }
    list.retain(|g| g.groups.first().map(|x| &x.id) != Some(&id));
    list.push(group);
}

/// REQ-TAB-114
fn take_saved_group(list: &mut Vec<Session>, id: &str) -> Option<Session> {
    let i = list
        .iter()
        .position(|g| g.groups.first().is_some_and(|x| x.id == id))?;
    Some(list.remove(i))
}

#[tauri::command]
fn group_save(app: AppHandle, session: SessionIn) {
    let state = app.state::<App>();
    let docs = state.docs.lock().unwrap();
    let deferred = state.deferred.lock().unwrap();
    let mut settings = state.settings.lock().unwrap();
    let group = session_from(&docs, &deferred, &mut settings, session);
    store_saved_group(&mut settings.saved_groups, group);
    let _ = state.store.save(&settings);
}

#[derive(Serialize)]
struct SavedGroupInfo {
    id: String,
    name: String,
    color: String,
    count: usize,
}

#[tauri::command]
fn group_saved_list(app: AppHandle) -> Vec<SavedGroupInfo> {
    let state = app.state::<App>();
    let settings = state.settings.lock().unwrap();
    settings
        .saved_groups
        .iter()
        .filter_map(|s| {
            let g = s.groups.first()?;
            Some(SavedGroupInfo {
                id: g.id.clone(),
                name: g.name.clone(),
                color: g.color.clone(),
                count: s.tabs.len(),
            })
        })
        .collect()
}

#[tauri::command]
fn group_saved_open(app: AppHandle, id: String) -> Option<SessionRestore> {
    let state = app.state::<App>();
    let session = {
        let mut settings = state.settings.lock().unwrap();
        let session = take_saved_group(&mut settings.saved_groups, &id)?;
        let _ = state.store.save(&settings);
        session
    };
    restore_session(&app, session)
}

#[tauri::command]
fn group_saved_delete(app: AppHandle, id: String) {
    let state = app.state::<App>();
    let mut settings = state.settings.lock().unwrap();
    take_saved_group(&mut settings.saved_groups, &id);
    let _ = state.store.save(&settings);
}

#[tauri::command]
fn session_start_get(app: AppHandle) -> SessionStart {
    app.state::<App>().settings.lock().unwrap().session_start
}

#[tauri::command]
fn session_start_set(app: AppHandle, mode: SessionStart) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let mut settings = state.settings.lock().unwrap();
    settings.session_start = mode;
    Ok(state.store.save(&settings)?)
}

fn author_of(app: &AppHandle) -> String {
    app.state::<App>().settings.lock().unwrap().author.clone()
}

#[tauri::command]
fn author_get(app: AppHandle) -> String {
    author_of(&app)
}

#[tauri::command]
fn author_set(app: AppHandle, author: String) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let mut settings = state.settings.lock().unwrap();
    settings.author = author.trim().chars().take(100).collect();
    Ok(state.store.save(&settings)?)
}

#[tauri::command]
fn language_get(app: AppHandle) -> String {
    app.state::<App>().settings.lock().unwrap().language.clone()
}

#[tauri::command]
fn language_set(app: AppHandle, language: String) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let mut settings = state.settings.lock().unwrap();
    settings.language = language
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(35)
        .collect();
    Ok(state.store.save(&settings)?)
}
#[tauri::command]
fn menu_set(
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
fn recent_list(app: AppHandle) -> Vec<String> {
    app.state::<App>()
        .settings
        .lock()
        .unwrap()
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
fn recent_open(app: AppHandle, window: tauri::WebviewWindow, index: usize) -> Result<(), IpcError> {
    let path = app
        .state::<App>()
        .settings
        .lock()
        .unwrap()
        .recent
        .get(index)
        .map(|r| PathBuf::from(&r.path));
    match path {
        Some(p) => open_path_in(&app, p, open_target(window.label())).map(|_| ()),
        None => Ok(()),
    }
}

#[tauri::command]
fn doc_view(app: AppHandle, doc: u64) -> Option<(u32, f32)> {
    let state = app.state::<App>();
    let path = state.docs.lock().unwrap().get(&DocId(doc))?.path.clone();
    let view = state.settings.lock().unwrap().view(&path.to_string_lossy());
    view
}

#[tauri::command]
fn doc_set_view(app: AppHandle, doc: u64, page: u32, zoom: f32) {
    let state = app.state::<App>();
    let Some(path) = state
        .docs
        .lock()
        .unwrap()
        .get(&DocId(doc))
        .map(|e| e.path.clone())
    else {
        return;
    };
    let mut s = state.settings.lock().unwrap();
    s.set_view(&path.to_string_lossy(), page, zoom.clamp(0.05, 16.0));
    let _ = state.store.save(&s);
}

#[tauri::command]
async fn synctex_inverse(
    app: AppHandle,
    doc: u64,
    page: u32,
    x: f32,
    y: f32,
) -> Result<(), IpcError> {
    synctex::inverse(&app, doc, page, x, y)
}

#[tauri::command]
fn doc_links(
    app: AppHandle,
    doc: u64,
    page: u32,
) -> Result<Vec<annowltate_domain::Link>, IpcError> {
    Ok(app.state::<App>().engine.links(DocId(doc), page)?)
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

/// The dialog plugin reports a custom-labelled button as `Custom(label)`, so map the answer back to a button index.
fn dialog_choice(answer: MessageDialogResult, labels: &[String; 3]) -> Option<usize> {
    match answer {
        MessageDialogResult::Yes => Some(0),
        MessageDialogResult::No => Some(1),
        MessageDialogResult::Custom(label) => labels.iter().position(|l| *l == label),
        _ => None,
    }
}

/// REQ-VIW-260, REQ-VIW-270
#[tauri::command]
async fn open_uri(
    app: AppHandle,
    uri: String,
    message: String,
    labels: [String; 3],
) -> Result<(), &'static str> {
    if !is_web_uri(&uri) {
        return Err("link.scheme_blocked");
    }
    let host = link_host(&uri);
    let known = app
        .state::<App>()
        .settings
        .lock()
        .unwrap()
        .allowed_domains
        .contains(&host);
    if !known {
        let shown = labels.clone();
        let [open, always, cancel] = labels;
        let a = app.clone();
        let text = format!("{message}\n\n{uri}");
        let always = always.replace("{}", &host);
        let answer = tauri::async_runtime::spawn_blocking(move || {
            a.dialog()
                .message(text)
                .buttons(MessageDialogButtons::YesNoCancelCustom(
                    open, always, cancel,
                ))
                .blocking_show_with_result()
        })
        .await
        .map_err(|_| "link.open_failed")?;
        match dialog_choice(answer, &shown) {
            Some(0) => {}
            Some(1) => {
                let state = app.state::<App>();
                let mut s = state.settings.lock().unwrap();
                s.allow_domain(&host);
                let _ = state.store.save(&s);
            }
            _ => return Ok(()),
        }
    }
    tauri_plugin_opener::open_url(uri, None::<&str>).map_err(|_| "link.open_failed")
}

#[tauri::command]
fn doc_outline(app: AppHandle, doc: u64) -> Result<Vec<annowltate_domain::OutlineItem>, IpcError> {
    Ok(app.state::<App>().engine.outline(DocId(doc))?)
}

fn fingerprint(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn write_file(app: &AppHandle, id: DocId, path: &Path, bytes: &[u8]) -> Result<(), IpcError> {
    require_authorized(app, path)?;
    app.state::<App>()
        .own_writes
        .lock()
        .unwrap()
        .insert(id, fingerprint(bytes));
    annowltate_watch::atomic_write(path, bytes).map_err(|e| IpcError {
        code: "file.unwritable",
        detail: e.to_string(),
    })
}

#[tauri::command]
fn doc_char_at(
    app: AppHandle,
    doc: u64,
    page: u32,
    point: [f32; 2],
) -> Result<Option<u32>, IpcError> {
    Ok(app.state::<App>().engine.char_at(DocId(doc), page, point)?)
}

#[tauri::command]
fn doc_text_span(
    app: AppHandle,
    doc: u64,
    page: u32,
    start: u32,
    end: u32,
) -> Result<TextSpan, IpcError> {
    Ok(app
        .state::<App>()
        .engine
        .text_span(DocId(doc), page, start, end)?)
}

/// REQ-VIW-285: words of a page, to fit the link preview to the destination's entry.
#[tauri::command]
fn doc_text_words(app: AppHandle, doc: u64, page: u32) -> Result<Vec<TextWord>, IpcError> {
    Ok(app.state::<App>().engine.text_words(DocId(doc), page)?)
}

#[tauri::command]
fn doc_unit_bounds(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
    unit: TextUnit,
) -> Result<Option<[u32; 2]>, IpcError> {
    Ok(app
        .state::<App>()
        .engine
        .unit_bounds(DocId(doc), page, index, unit)?)
}

#[tauri::command]
fn doc_text_rects(
    app: AppHandle,
    doc: u64,
    page: u32,
    region: [f32; 4],
) -> Result<Vec<[f32; 4]>, IpcError> {
    Ok(app
        .state::<App>()
        .engine
        .snap_text(DocId(doc), page, region)?)
}

#[tauri::command]
fn app_quit(app: AppHandle) {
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
fn app_print(window: tauri::WebviewWindow) -> Result<(), IpcError> {
    window.print().map_err(|e| IpcError {
        code: "print.failed",
        detail: e.to_string(),
    })
}

fn emit_dirty<R: Runtime>(app: &AppHandle<R>, id: DocId) {
    let dirty = app
        .state::<App>()
        .edits
        .lock()
        .unwrap()
        .get(&id)
        .is_some_and(Edits::dirty);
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
        let mut all = state.edits.lock().unwrap();
        let edits = all.entry(id).or_default();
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
fn doc_undo(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    step(&app, doc, true)
}

#[tauri::command]
fn doc_redo(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    step(&app, doc, false)
}

fn saved_bytes(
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
fn save_doc(app: &AppHandle, id: DocId) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let path = state
        .docs
        .lock()
        .unwrap()
        .get(&id)
        .map(|e| e.path.clone())
        .ok_or(DomainError::UnknownDoc)?;
    let full = state.full_rewrite.lock().unwrap().contains(&id);
    let bytes = saved_bytes(&state.engine, id, &path, full)?;
    write_file(app, id, &path, &bytes)?;
    state.full_rewrite.lock().unwrap().remove(&id);
    state
        .edits
        .lock()
        .unwrap()
        .entry(id)
        .or_default()
        .mark_saved();
    emit_dirty(app, id);
    Ok(())
}

#[tauri::command]
fn doc_save(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    save_doc(&app, DocId(doc))
}

/// REQ-PLT-80
#[tauri::command]
async fn doc_save_as(app: AppHandle, doc: u64, suffix: Option<String>) -> Result<bool, IpcError> {
    let name = suffix.and_then(|suffix| {
        let state = app.state::<App>();
        let docs = state.docs.lock().unwrap();
        docs.get(&DocId(doc))
            .map(|e| format!("{}{suffix}.pdf", e.name.trim_end_matches(".pdf")))
    });
    let picked = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || {
            let dialog = app.dialog().file().add_filter("PDF", &["pdf"]);
            match name {
                Some(name) => dialog.set_file_name(name),
                None => dialog,
            }
            .blocking_save_file()
        }
    })
    .await
    .map_err(|e| IpcError {
        code: "dialog.failed",
        detail: e.to_string(),
    })?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    let source = app
        .state::<App>()
        .docs
        .lock()
        .unwrap()
        .get(&DocId(doc))
        .map(|e| e.path.clone())
        .ok_or(DomainError::UnknownDoc)?;
    let full = app
        .state::<App>()
        .full_rewrite
        .lock()
        .unwrap()
        .contains(&DocId(doc));
    let bytes = saved_bytes(&app.state::<App>().engine, DocId(doc), &source, full)?;
    authorize(&app, &path);
    write_new(&app, &path, &bytes)?;
    let _ = open_new(&app, path, &doc_target(&app, DocId(doc)));
    discard_doc(&app, DocId(doc));
    Ok(true)
}

#[tauri::command]
async fn settings_export(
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

fn discard_doc(app: &AppHandle, id: DocId) {
    let state = app.state::<App>();
    state.edits.lock().unwrap().remove(&id);
    state.full_rewrite.lock().unwrap().remove(&id);
    state.own_writes.lock().unwrap().remove(&id);
    if let Some(entry) = state.docs.lock().unwrap().remove(&id) {
        state.closed.lock().unwrap().push(entry.path);
    }
    if let Some(path) = state.deferred.lock().unwrap().remove(&id) {
        state.closed.lock().unwrap().push(path);
    }
    state.owners.lock().unwrap().remove(&id);
    state.engine.close(id);
}

fn ask_unsaved(app: &AppHandle, message: String, labels: [String; 3]) -> MessageDialogResult {
    let [save, discard, cancel] = labels;
    app.dialog()
        .message(message)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            save, discard, cancel,
        ))
        .blocking_show_with_result()
}

#[tauri::command]
async fn doc_close(
    app: AppHandle,
    doc: u64,
    message: String,
    labels: [String; 3],
) -> Result<bool, IpcError> {
    let id = DocId(doc);
    let dirty = app
        .state::<App>()
        .edits
        .lock()
        .unwrap()
        .get(&id)
        .is_some_and(Edits::dirty);
    if dirty {
        let a = app.clone();
        let shown = labels.clone();
        let answer = tauri::async_runtime::spawn_blocking(move || ask_unsaved(&a, message, labels))
            .await
            .map_err(|e| IpcError {
                code: "dialog.failed",
                detail: e.to_string(),
            })?;
        match dialog_choice(answer, &shown) {
            Some(0) => save_doc(&app, id)?,
            Some(1) => {}
            _ => return Ok(false),
        }
    }
    discard_doc(&app, id);
    Ok(true)
}

fn edit_doc(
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

fn commit(app: &AppHandle, id: DocId, before: Vec<u8>, bytes: Vec<u8>) {
    app.state::<App>()
        .edits
        .lock()
        .unwrap()
        .entry(id)
        .or_default()
        .record(before);
    reload(app, id, bytes);
    emit_dirty(app, id);
}

fn edit_bytes(
    app: &AppHandle,
    doc: u64,
    change: impl FnOnce(&[u8]) -> Result<Vec<u8>, DomainError>,
) -> Result<(), IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    let bytes = change(&before)?;
    commit(app, id, before, bytes);
    Ok(())
}

async fn on_dialog<T: Send + 'static>(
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

fn pdf_filter() -> (&'static str, &'static [&'static str]) {
    ("PDF", &["pdf"])
}

fn pdf_dialog(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let (name, extensions) = pdf_filter();
    app.dialog().file().add_filter(name, extensions)
}

#[tauri::command]
fn doc_pages_delete(app: AppHandle, doc: u64, pages: Vec<u32>) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::rebuild(b, |n| (0..n).filter(|p| !pages.contains(p)).collect())
    })
}

#[tauri::command]
fn doc_pages_move(app: AppHandle, doc: u64, pages: Vec<u32>, to: u32) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::rebuild(b, |n| annowltate_pdf::moved_order(n, &pages, to))
    })
}

#[tauri::command]
fn doc_pages_insert_blank(app: AppHandle, doc: u64, at: u32) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| annowltate_pdf::insert(b, at, None))
}

#[tauri::command]
async fn doc_pages_insert_files(app: AppHandle, doc: u64, at: u32) -> Result<bool, IpcError> {
    let picked = on_dialog(&app, |a| pdf_dialog(&a).blocking_pick_files()).await?;
    let paths: Vec<PathBuf> = picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect();
    if paths.is_empty() {
        return Ok(false);
    }
    paths.iter().for_each(|p| authorize(&app, p));
    let files = paths
        .iter()
        .map(|p| FsSource.read_all(p))
        .collect::<Result<Vec<_>, _>>()?;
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
}

#[tauri::command]
async fn files_merge(app: AppHandle) -> Result<bool, IpcError> {
    let picked = on_dialog(&app, |a| pdf_dialog(&a).blocking_pick_files()).await?;
    let paths: Vec<PathBuf> = picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect();
    if paths.is_empty() {
        return Ok(false);
    }
    let Some(target) = on_dialog(&app, |a| pdf_dialog(&a).blocking_save_file())
        .await?
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(false);
    };
    paths.iter().for_each(|p| authorize(&app, p));
    let files = paths
        .iter()
        .map(|p| FsSource.read_all(p))
        .collect::<Result<Vec<_>, _>>()?;
    let refs: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
    let out = annowltate_pdf::merge(&refs)?;
    authorize(&app, &target);
    write_new(&app, &target, &out)?;
    let _ = open_new(&app, target, &default_target(&app));
    Ok(true)
}

#[tauri::command]
async fn doc_pages_extract(app: AppHandle, doc: u64, pages: Vec<u32>) -> Result<bool, IpcError> {
    let picked = on_dialog(&app, |a| pdf_dialog(&a).blocking_save_file()).await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    let bytes = app.state::<App>().engine.save(DocId(doc))?;
    let out = annowltate_pdf::rebuild(&bytes, |_| pages)?;
    authorize(&app, &path);
    write_new(&app, &path, &out)?;
    let _ = open_new(&app, path, &doc_target(&app, DocId(doc)));
    Ok(true)
}

#[tauri::command]
async fn doc_pages_split(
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
    let state = app.state::<App>();
    let stem = state
        .docs
        .lock()
        .unwrap()
        .get(&DocId(doc))
        .map(|e| e.name.trim_end_matches(".pdf").to_owned())
        .unwrap_or_default();
    let bytes = state.engine.save(DocId(doc))?;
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
}

fn write_new<R: Runtime>(app: &AppHandle<R>, path: &Path, bytes: &[u8]) -> Result<(), IpcError> {
    require_authorized(app, path)?;
    annowltate_watch::atomic_write(path, bytes).map_err(|e| IpcError {
        code: "file.unwritable",
        detail: e.to_string(),
    })
}

#[tauri::command]
fn doc_markup(
    app: AppHandle,
    doc: u64,
    page: u32,
    kind: MarkupKind,
    region: [f32; 4],
    rgb: [u8; 3],
) -> Result<(), IpcError> {
    let rects = app
        .state::<App>()
        .engine
        .snap_text(DocId(doc), page, region)?;
    if rects.is_empty() {
        return Ok(());
    }
    markup_rects(&app, DocId(doc), page, kind, &rects, rgb)
}

#[tauri::command]
fn doc_markup_rects(
    app: AppHandle,
    doc: u64,
    page: u32,
    kind: MarkupKind,
    rects: Vec<[f32; 4]>,
    rgb: [u8; 3],
) -> Result<(), IpcError> {
    if rects.is_empty() {
        return Ok(());
    }
    markup_rects(&app, DocId(doc), page, kind, &rects, rgb)
}

fn markup_rects(
    app: &AppHandle,
    id: DocId,
    page: u32,
    kind: MarkupKind,
    rects: &[[f32; 4]],
    rgb: [u8; 3],
) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let before = state.engine.save(id)?;
    state
        .engine
        .add_markup(id, page, kind, rects, rgb, &author_of(app))?;
    let bytes = state.engine.save(id)?;
    commit(app, id, before, bytes);
    Ok(())
}

#[derive(serde::Deserialize)]
struct AnnotationSpec {
    kind: String,
    rect: [f32; 4],
    points: Vec<[f32; 2]>,
    text: String,
    rgb: [u8; 3],
    width: f32,
    opacity: f32,
}

#[tauri::command]
fn doc_annotate(app: AppHandle, doc: u64, page: u32, spec: AnnotationSpec) -> Result<(), IpcError> {
    let AnnotationSpec {
        kind,
        rect,
        points,
        text,
        rgb,
        width,
        opacity,
    } = spec;
    let shape = match kind.as_str() {
        "rect" => annowltate_pdf::Shape::Rect,
        "ellipse" => annowltate_pdf::Shape::Ellipse,
        "ink" => annowltate_pdf::Shape::Ink(points),
        "line" | "arrow" => match points[..] {
            [a, b] => annowltate_pdf::Shape::Line([a, b], kind == "arrow"),
            _ => {
                return Err(IpcError {
                    code: "annotation.kind",
                    detail: kind,
                })
            }
        },
        "note" => annowltate_pdf::Shape::Note(text),
        "freetext" => annowltate_pdf::Shape::FreeText(text),
        _ => {
            return Err(IpcError {
                code: "annotation.kind",
                detail: kind,
            })
        }
    };
    let author = author_of(&app);
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::add_annotation(
            b,
            page,
            &shape,
            rect,
            rgb,
            width.clamp(0.5, 40.0),
            opacity.clamp(0.0, 1.0),
            &author,
        )
    })
}

const SIGNATURE_MAX_B64: usize = 3_000_000;

fn signatures_edit(
    app: &AppHandle,
    f: impl FnOnce(&mut Vec<String>) -> Result<(), IpcError>,
) -> Result<Vec<String>, IpcError> {
    let state = app.state::<App>();
    let mut s = state.settings.lock().unwrap();
    f(&mut s.signatures)?;
    let _ = state.store.save(&s);
    Ok(s.signatures.clone())
}

#[tauri::command]
fn sig_list(app: AppHandle) -> Vec<String> {
    app.state::<App>()
        .settings
        .lock()
        .unwrap()
        .signatures
        .clone()
}

#[tauri::command]
fn sig_add(app: AppHandle, png: String) -> Result<Vec<String>, IpcError> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&png)
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    if png.len() > SIGNATURE_MAX_B64 || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err(DomainError::PdfInvalid("signature image".into()).into());
    }
    signatures_edit(&app, |l| {
        l.push(png);
        Ok(())
    })
}

#[tauri::command]
fn sig_remove(app: AppHandle, index: usize) -> Result<Vec<String>, IpcError> {
    signatures_edit(&app, |l| {
        if index < l.len() {
            l.remove(index);
        }
        Ok(())
    })
}

#[tauri::command]
fn doc_place_signature(
    app: AppHandle,
    doc: u64,
    page: u32,
    rect: [f32; 4],
    index: usize,
) -> Result<(), IpcError> {
    use base64::Engine;
    let png = app
        .state::<App>()
        .settings
        .lock()
        .unwrap()
        .signatures
        .get(index)
        .cloned()
        .ok_or_else(|| DomainError::PdfInvalid("signature".into()))?;
    let image = base64::engine::general_purpose::STANDARD
        .decode(png)
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::embed_image(b, page, rect, &image)
    })
}

#[derive(serde::Serialize)]
struct FormFieldDto {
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
async fn doc_form_fields(app: AppHandle, doc: u64) -> Result<Vec<Vec<FormFieldDto>>, IpcError> {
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
}

#[tauri::command]
fn doc_form_set(app: AppHandle, doc: u64, id: u32, value: String) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| annowltate_pdf::set_form_field(b, id, &value))
}

#[derive(Serialize)]
struct AnnotationDto {
    page: u32,
    index: u32,
    kind: String,
    contents: String,
    author: String,
    editable: bool,
    rect: [f32; 4],
    color: Option<[u8; 3]>,
    covered: String,
}

#[tauri::command]
fn doc_annotations(app: AppHandle, doc: u64) -> Result<Vec<AnnotationDto>, IpcError> {
    let state = app.state::<App>();
    let bytes = state.engine.save(DocId(doc))?;
    Ok(annowltate_pdf::list_annotations(&bytes)?
        .into_iter()
        .map(|a| {
            let covered = a
                .covered
                .and_then(|r| state.engine.text_in(DocId(doc), a.page, r).ok())
                .unwrap_or_default();
            AnnotationDto {
                page: a.page,
                index: a.index,
                kind: a.kind,
                contents: a.contents,
                author: a.author,
                editable: a.editable,
                rect: a.rect,
                color: a.color,
                covered,
            }
        })
        .collect())
}

#[tauri::command]
fn doc_annotation_delete(app: AppHandle, doc: u64, page: u32, index: u32) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::remove_annotation_index(b, page, index)
    })
}

#[tauri::command]
fn doc_annotation_contents(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
    contents: String,
) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::set_annotation_contents(b, page, index, &contents)
    })
}

#[tauri::command]
fn doc_annotation_reply(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
    contents: String,
) -> Result<(), IpcError> {
    let author = author_of(&app);
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::reply_annotation(b, page, index, &contents, &author)
    })
}

#[tauri::command]
fn doc_form_reset(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    edit_bytes(&app, doc, annowltate_pdf::reset_form)
}

#[tauri::command]
fn doc_form_flatten(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    edit_bytes(&app, doc, annowltate_pdf::flatten_form)
}

#[derive(Deserialize)]
struct RedactPage {
    page: u32,
    rects: Vec<[f32; 4]>,
}

#[derive(Serialize)]
struct RedactReport {
    raster_pages: Vec<u32>,
}

fn redact_pages(
    before: &[u8],
    pages: &[RedactPage],
    fill: [u8; 3],
    render: impl Fn(u32, f32) -> Result<Bitmap, DomainError>,
) -> Result<(Vec<u8>, Vec<u32>), DomainError> {
    let mut bytes = before.to_vec();
    let mut raster_pages = Vec::new();
    for RedactPage { page, rects } in pages {
        let exact = annowltate_pdf::remove_under_marks(&bytes, *page, rects, fill);
        let (next, raster) = redact_page(&bytes, *page, rects, fill, exact, |scale| {
            render(*page, scale)
        })?;
        bytes = next;
        raster_pages.extend(raster);
    }
    Ok((bytes, raster_pages))
}

fn redact_page(
    before: &[u8],
    page: u32,
    rects: &[[f32; 4]],
    fill: [u8; 3],
    exact: Result<Option<Vec<u8>>, DomainError>,
    render: impl FnOnce(f32) -> Result<Bitmap, DomainError>,
) -> Result<(Vec<u8>, Option<u32>), DomainError> {
    if let Ok(Some(bytes)) = exact {
        return Ok((bytes, None));
    }
    const SCALE: f32 = 2.0;
    let mut bmp = render(SCALE)?;
    annowltate_pdf::burn(&mut bmp.rgba, bmp.width, bmp.height, SCALE, rects, fill);
    let bytes =
        annowltate_pdf::flatten_page(before, page, &bmp.rgba, bmp.width, bmp.height, SCALE)?;
    Ok((bytes, Some(page)))
}

#[tauri::command]
fn doc_redact(
    app: AppHandle,
    doc: u64,
    pages: Vec<RedactPage>,
    sanitize: bool,
    confirmed: bool,
    fill: [u8; 3],
) -> Result<RedactReport, IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    if !confirmed && annowltate_pdf::has_digital_signature(&before)? {
        return Err(IpcError {
            code: "signature.rewrite",
            detail: String::new(),
        });
    }
    let (bytes, raster_pages) = redact_pages(&before, &pages, fill, |page, scale| {
        app.state::<App>().engine.render(id, page, scale)
    })?;
    let bytes = if sanitize {
        annowltate_pdf::sanitize(&bytes)?
    } else {
        bytes
    };
    commit(&app, id, before, bytes);
    app.state::<App>().full_rewrite.lock().unwrap().insert(id);
    Ok(RedactReport { raster_pages })
}

#[tauri::command]
fn doc_metadata(app: AppHandle, doc: u64) -> Result<[String; 8], IpcError> {
    let bytes = app.state::<App>().engine.save(DocId(doc))?;
    Ok(annowltate_pdf::metadata_all(&bytes)?)
}

#[tauri::command]
fn doc_xmp(app: AppHandle, doc: u64) -> Result<String, IpcError> {
    let bytes = app.state::<App>().engine.save(DocId(doc))?;
    Ok(annowltate_pdf::xmp_packet(&bytes)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocProperties {
    version: String,
    pages: usize,
    first_page_size: Option<[f64; 2]>,
    file_size: usize,
    encrypted: bool,
    tagged: bool,
    pdfa: String,
    conflicts: Vec<PropConflict>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PropConflict {
    field: &'static str,
    info: String,
    xmp: String,
}

#[tauri::command]
fn doc_properties(app: AppHandle, doc: u64) -> Result<DocProperties, IpcError> {
    let bytes = app.state::<App>().engine.save(DocId(doc))?;
    let p = annowltate_pdf::properties(&bytes)?;
    Ok(DocProperties {
        version: p.version,
        pages: p.pages,
        first_page_size: p.first_page_size,
        file_size: p.file_size,
        encrypted: p.encrypted,
        tagged: p.tagged,
        pdfa: p.pdfa,
        conflicts: p
            .conflicts
            .into_iter()
            .map(|c| PropConflict {
                field: c.field,
                info: c.info,
                xmp: c.xmp,
            })
            .collect(),
    })
}

#[tauri::command]
fn doc_signed(app: AppHandle, doc: u64) -> Result<bool, IpcError> {
    let bytes = app.state::<App>().engine.save(DocId(doc))?;
    Ok(annowltate_pdf::has_digital_signature(&bytes)?)
}

#[tauri::command]
fn doc_set_metadata(app: AppHandle, doc: u64, values: [String; 4]) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| annowltate_pdf::set_metadata(b, &values))
}

#[derive(Serialize)]
struct PdfaReport {
    blockers: Vec<annowltate_domain::PdfaBlocker>,
    ghostscript: bool,
}

#[tauri::command]
async fn doc_pdfa_check(app: AppHandle, doc: u64, unicode: bool) -> Result<PdfaReport, IpcError> {
    let bytes = app.state::<App>().engine.save(DocId(doc))?;
    Ok(PdfaReport {
        blockers: annowltate_pdf::pdfa_check(&bytes, unicode)?,
        ghostscript: annowltate_watch::ghostscript().is_some(),
    })
}

/// REQ-PDA-70: the Ghostscript result must pass the built-in check before it is offered.
fn pdfa_ghostscript(bytes: &[u8]) -> Result<(Vec<u8>, Vec<String>), IpcError> {
    let failed = |detail: String| IpcError {
        code: "pdfa.converter",
        detail,
    };
    let gs = annowltate_watch::ghostscript().ok_or_else(|| failed("not installed".into()))?;
    let out = annowltate_watch::ghostscript_pdfa(&gs, bytes, &annowltate_pdf::srgb_icc())
        .map_err(|e| failed(e.to_string()))?;
    let left = annowltate_pdf::pdfa_check(&out, false)?;
    if !left.is_empty() || !annowltate_pdf::claims_pdfa(&out) {
        let codes: Vec<String> = left.into_iter().map(|b| b.code).collect();
        return Err(DomainError::PdfaBlocked(codes.join(",")).into());
    }
    Ok((out, vec!["ghostscript".into()]))
}

/// REQ-PDA-60: the result goes to a new file; the source file stays unchanged.
#[tauri::command]
async fn doc_pdfa_convert(
    app: AppHandle,
    doc: u64,
    ghostscript: bool,
    unicode: bool,
    confirmed: bool,
) -> Result<Option<Vec<String>>, IpcError> {
    if ghostscript && unicode {
        return Err(IpcError {
            code: "pdfa.converter",
            detail: "PDF/A-2u needs the built-in converter".into(),
        });
    }
    let state = app.state::<App>();
    let bytes = state.engine.save(DocId(doc))?;
    if !confirmed && annowltate_pdf::has_digital_signature(&bytes)? {
        return Err(IpcError {
            code: "signature.rewrite",
            detail: String::new(),
        });
    }
    let (out, removed) = if ghostscript {
        pdfa_ghostscript(&bytes)?
    } else {
        annowltate_pdf::pdfa_convert(&bytes, unicode)?
    };
    let (source, stem) = state
        .docs
        .lock()
        .unwrap()
        .get(&DocId(doc))
        .map(|e| (e.path.clone(), e.name.trim_end_matches(".pdf").to_owned()))
        .unwrap_or_default();
    let name = format!("{stem}-pdfa.pdf");
    let picked = on_dialog(&app, move |a| {
        pdf_dialog(&a).set_file_name(name).blocking_save_file()
    })
    .await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    if path == source {
        return Err(IpcError {
            code: "pdfa.same_file",
            detail: String::new(),
        });
    }
    authorize(&app, &path);
    write_new(&app, &path, &out)?;
    let _ = open_new(&app, path, &doc_target(&app, DocId(doc)));
    Ok(Some(removed))
}

#[tauri::command]
fn doc_annotation_move(
    app: AppHandle,
    doc: u64,
    page: u32,
    at: [f32; 2],
    by: [f32; 2],
) -> Result<(), IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    if let Some(bytes) =
        annowltate_pdf::move_annotation_at(&before, page, at[0], at[1], by[0], by[1])?
    {
        commit(&app, id, before, bytes);
    }
    Ok(())
}

#[tauri::command]
fn doc_annotation_resize(
    app: AppHandle,
    doc: u64,
    page: u32,
    at: [f32; 2],
    by: [f32; 2],
) -> Result<(), IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    if let Some(bytes) =
        annowltate_pdf::resize_annotation_at(&before, page, at[0], at[1], by[0], by[1])?
    {
        commit(&app, id, before, bytes);
    }
    Ok(())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn doc_annotation_style(
    app: AppHandle,
    doc: u64,
    page: u32,
    at: [f32; 2],
    rgb: Option<[u8; 3]>,
    fill: Option<[u8; 3]>,
    keep_fill: bool,
    width: f32,
    opacity: f32,
    font_size: Option<f32>,
    border: Option<[u8; 3]>,
    keep_border: bool,
) -> Result<(), IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    if let Some(bytes) = annowltate_pdf::restyle_annotation_at(
        &before,
        page,
        at[0],
        at[1],
        rgb,
        (!keep_fill).then_some(fill),
        width.clamp(0.5, 40.0),
        opacity.clamp(0.0, 1.0),
        font_size,
        (!keep_border).then_some(border),
    )? {
        commit(&app, id, before, bytes);
    }
    Ok(())
}

#[tauri::command]
fn doc_annotation_remove(
    app: AppHandle,
    doc: u64,
    page: u32,
    x: f32,
    y: f32,
) -> Result<(), IpcError> {
    let id = DocId(doc);
    let before = app.state::<App>().engine.save(id)?;
    if let Some(bytes) = annowltate_pdf::remove_annotation_at(&before, page, x, y)? {
        commit(&app, id, before, bytes);
    }
    Ok(())
}

#[tauri::command]
fn doc_page_edit(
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
fn doc_search(
    app: AppHandle,
    doc: u64,
    query: String,
    match_case: bool,
) -> Result<Vec<annowltate_domain::SearchHit>, IpcError> {
    Ok(app
        .state::<App>()
        .engine
        .search(DocId(doc), &query, match_case)?)
}

#[tauri::command]
fn tab_reopen(app: AppHandle, window: tauri::WebviewWindow) -> Result<Option<u64>, IpcError> {
    let path = app.state::<App>().closed.lock().unwrap().pop();
    path.map(|p| open_path_in(&app, p, open_target(window.label())).map(|id| id.0))
        .transpose()
}

/// owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}: body is u32 LE width, u32 LE height, then RGBA.
fn tile(app: &AppHandle, path: &str) -> Result<Vec<u8>, StatusCode> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let (parts, annotations) = match parts.as_slice() {
        [.., "plain"] => (&parts[..parts.len() - 1], false),
        _ => (&parts[..], true),
    };
    let ["tile", doc, rev, page, scale, x, y] = parts[..] else {
        return Err(StatusCode::NOT_FOUND);
    };
    let (doc, rev, page, scale, x, y): (u64, u32, u32, f32, u32, u32) = (
        doc.parse().map_err(|_| StatusCode::BAD_REQUEST)?,
        rev.parse().map_err(|_| StatusCode::BAD_REQUEST)?,
        page.parse().map_err(|_| StatusCode::BAD_REQUEST)?,
        scale.parse().map_err(|_| StatusCode::BAD_REQUEST)?,
        x.parse().map_err(|_| StatusCode::BAD_REQUEST)?,
        y.parse().map_err(|_| StatusCode::BAD_REQUEST)?,
    );
    if !(0.05..=16.0).contains(&scale) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let state = app.state::<App>();
    match state.docs.lock().unwrap().get(&DocId(doc)) {
        Some(e) if e.rev == rev => {}
        _ => return Err(StatusCode::GONE),
    }
    let bmp = state
        .engine
        .render_tile_with(DocId(doc), page, scale, x, y, annotations)
        .map_err(|e| match e {
            DomainError::PageOutOfRange => StatusCode::NOT_FOUND,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    let mut body = Vec::with_capacity(8 + bmp.rgba.len());
    body.extend_from_slice(&bmp.width.to_le_bytes());
    body.extend_from_slice(&bmp.height.to_le_bytes());
    body.extend_from_slice(&bmp.rgba);
    Ok(body)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(w) = app.get_webview_window(&default_target(app)) {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            if let Some(req) = synctex::forward_request(&args) {
                synctex::forward_or_notify(app, req);
            } else if let Some(p) = startup_path(&args) {
                open_or_queue(app, p);
            }
        }))
        .register_asynchronous_uri_scheme_protocol("owl", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let path = request.uri().path().to_string();
            std::thread::spawn(move || {
                let resp = match tile(&app, &path) {
                    Ok(body) => Response::builder()
                        .header("content-type", "application/octet-stream")
                        .header("access-control-allow-origin", "*")
                        .body(body),
                    Err(code) => Response::builder().status(code).body(Vec::new()),
                };
                responder.respond(resp.unwrap());
            });
        })
        .invoke_handler(tauri::generate_handler![
            doc_open,
            doc_unlock,
            doc_close,
            doc_links,
            doc_outline,
            doc_markup,
            doc_annotate,
            doc_annotation_remove,
            doc_signed,
            doc_annotation_move,
            doc_annotation_resize,
            doc_annotations,
            doc_annotation_delete,
            doc_annotation_contents,
            doc_annotation_reply,
            doc_annotation_style,
            doc_ocr,
            ocr_cancel,
            ocr_languages,
            ocr_components::components_status,
            ocr_components::components_install,
            ocr_components::components_remove,
            ocr_components::components_cancel,
            sig_list,
            sig_add,
            sig_remove,
            doc_place_signature,
            doc_metadata,
            doc_properties,
            doc_xmp,
            doc_redact,
            doc_form_fields,
            doc_form_set,
            doc_form_reset,
            doc_form_flatten,
            doc_set_metadata,
            doc_pdfa_check,
            doc_pdfa_convert,
            doc_undo,
            doc_redo,
            doc_save,
            doc_save_as,
            settings_export,
            doc_char_at,
            doc_text_span,
            doc_text_words,
            doc_unit_bounds,
            doc_markup_rects,
            doc_text_rects,
            app_print,
            app_quit,
            doc_page_edit,
            doc_pages_delete,
            doc_pages_move,
            doc_pages_insert_blank,
            doc_pages_insert_files,
            files_merge,
            doc_pages_extract,
            doc_pages_split,
            tab_reopen,
            recent_list,
            recent_open,
            doc_view,
            doc_set_view,
            doc_search,
            session_save,
            group_save,
            group_saved_list,
            group_saved_open,
            group_saved_delete,
            author_get,
            author_set,
            language_get,
            language_set,
            menu_set,
            session_start_get,
            session_start_set,
            session_restore_last,
            session_ask_pending,
            settle_get,
            settle_set,
            doc_live_set,
            doc_reload_disk,
            synctex_inverse,
            synctex::synctex_editor_get,
            synctex::synctex_editor_set,
            open_uri,
            app_ready,
            tab_load,
            tab_relocate,
            tab_detach,
            window_new,
            tab_adopt,
            tab_move
        ])
        .on_window_event(|window, event| {
            remember_window(window, event);
            if let WindowEvent::Focused(true) = event {
                if detached_doc(window.label()).is_none() {
                    *window.state::<App>().last_active.lock().unwrap() = window.label().to_owned();
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let dirty = match detached_doc(window.label()) {
                    Some(id) => window
                        .state::<App>()
                        .edits
                        .lock()
                        .unwrap()
                        .get(&id)
                        .is_some_and(Edits::dirty),
                    None if is_secondary(window.label()) => {
                        has_unsaved_in(window.app_handle(), window.label())
                    }
                    None => has_unsaved(window.app_handle()),
                };
                if dirty {
                    api.prevent_close();
                    let _ = window.emit_to(window.label(), "app:close_requested", ());
                }
            }
            if let WindowEvent::Destroyed = event {
                if is_secondary(window.label()) {
                    for id in docs_of(window.app_handle(), window.label()) {
                        discard_doc(window.app_handle(), id);
                    }
                }
                if let Some(id) = detached_doc(window.label()) {
                    if !window.state::<App>().handed_off.lock().unwrap().remove(&id) {
                        discard_doc(window.app_handle(), id);
                    }
                }
            }
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                for p in paths.iter().filter(|p| is_pdf(p)) {
                    if is_secondary(window.label()) {
                        let _ = open_path_in(window.app_handle(), p.clone(), window.label());
                    } else {
                        open_or_queue(window.app_handle(), p.clone());
                    }
                }
            }
        })
        .on_menu_event(menu::on_event)
        .setup(|app| {
            let engine =
                PdfiumEngine::new(&pdfium_dir(app.handle())).map_err(|e| format!("pdfium: {e}"))?;
            let store = JsonSettings(
                app.path()
                    .app_config_dir()
                    .map_err(|e| format!("config dir: {e}"))?
                    .join("settings.json"),
            );
            let settings = store.load();
            if let Ok(root) = ocr_components::root(app.handle()) {
                if let Err(e) = annowltate_watch::recover(&root) {
                    eprintln!("ocr engine recovery failed: {e}");
                }
            }
            menu::set(app.handle(), &settings.language, &HashMap::new(), &[])?;
            if let Some(w) = app.get_webview_window("main") {
                restore_window(&w, settings.window, settings.window_maximized);
            }
            app.manage(App {
                settings: Mutex::new(settings),
                closed: Mutex::new(Vec::new()),
                authorized: Mutex::new(HashSet::new()),
                edits: Mutex::new(HashMap::new()),
                full_rewrite: Mutex::new(HashSet::new()),
                own_writes: Mutex::new(HashMap::new()),
                handed_off: Mutex::new(HashSet::new()),
                owners: Mutex::new(HashMap::new()),
                last_active: Mutex::new(MAIN.to_owned()),
                opening: Mutex::new(()),
                store,
                ocr_cancel: AtomicBool::new(false),
                engine: Arc::new(engine),
                docs: Mutex::new(HashMap::new()),
                locked: Mutex::new(HashMap::new()),
                deferred: Mutex::new(HashMap::new()),
                next_id: AtomicU64::new(1),
                startup: Mutex::new(
                    startup_path(&std::env::args().collect::<Vec<_>>())
                        .into_iter()
                        .collect(),
                ),
                ready: AtomicBool::new(false),
                synctex_forward: Mutex::new(synctex::forward_request(
                    &std::env::args().collect::<Vec<_>>(),
                )),
            });
            let early = std::mem::take(&mut *EARLY_OPENS.lock().unwrap());
            app.state::<App>().startup.lock().unwrap().extend(early);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building annowltate")
        .run(|_app, event| match event {
            #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
            tauri::RunEvent::Opened { urls } => {
                for p in opened_pdfs(&urls) {
                    open_or_queue(_app, p);
                }
            }
            _ => {}
        });
}

fn remember_window(window: &tauri::Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    let Some(state) = window.try_state::<App>() else {
        return;
    };
    match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            if window.is_minimized().unwrap_or(true) {
                return;
            }
            let maximized = window.is_maximized().unwrap_or(false);
            let mut settings = state.settings.lock().unwrap();
            settings.window_maximized = maximized;
            if maximized {
                return;
            }
            if let (Ok(p), Ok(s)) = (window.outer_position(), window.outer_size()) {
                settings.window = Some([p.x, p.y, s.width as i32, s.height as i32]);
            }
        }
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
            let settings = state.settings.lock().unwrap();
            let _ = state.store.save(&settings);
        }
        _ => {}
    }
}

fn restore_window(window: &tauri::WebviewWindow, saved: Option<[i32; 4]>, maximized: bool) {
    let monitors: Vec<[i32; 4]> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            [p.x, p.y, s.width as i32, s.height as i32]
        })
        .collect();
    if let Some([x, y, w, h]) = saved.and_then(|s| fit_window(s, &monitors)) {
        let _ = window.set_size(tauri::PhysicalSize::new(w as u32, h as u32));
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
    if maximized {
        let _ = window.maximize();
    }
}

fn fit_window(saved: [i32; 4], monitors: &[[i32; 4]]) -> Option<[i32; 4]> {
    let [x, y, w, h] = saved;
    if w < 200 || h < 200 {
        return None;
    }
    let overlap = |m: &[i32; 4]| {
        let ox = (x + w).min(m[0] + m[2]) - x.max(m[0]);
        let oy = (y + h).min(m[1] + m[3]) - y.max(m[1]);
        if ox > 0 && oy > 0 {
            i64::from(ox) * i64::from(oy)
        } else {
            0
        }
    };
    let m = monitors.iter().max_by_key(|m| overlap(m))?;
    if overlap(m) == 0 {
        return None;
    }
    let (w, h) = (w.min(m[2]), h.min(m[3]));
    Some([
        x.clamp(m[0], m[0] + m[2] - w),
        y.clamp(m[1], m[1] + m[3] - h),
        w,
        h,
    ])
}

#[cfg(test)]
mod tests {
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
    use super::opened_pdfs;
    use super::{
        adopt, authorize, detach_window, detached_doc, detached_label, move_to_main, open_or_queue,
        open_path, pdfium_dir, write_new, App, Edits,
    };
    use super::{
        dedup_session_tabs, dialog_choice, doc_for_path, is_authorized, is_pdf, is_web_uri,
        link_host, offer_restore, pdf_filter, redact_page, redact_pages, remember_session,
        restore_status, saved_bytes, startup_path, RedactPage, RestoreStatus,
    };
    use super::{docs_of, is_secondary, open_path_in, open_target, owner_of, MAIN};
    use super::{store_saved_group, take_saved_group};
    use annowltate_domain::{
        Bitmap, DocId, DomainError, PageEdit, PdfEngine, Session, SessionStart, SessionTab,
        Settings, SourceFiles,
    };
    use annowltate_pdf::PdfiumEngine;
    use annowltate_watch::FsSource;
    use std::collections::HashMap;
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::sync::Mutex;
    use tauri::Manager;

    const BLACK: [u8; 3] = [0, 0, 0];

    fn white(scale: f32) -> Result<Bitmap, DomainError> {
        let (width, height) = ((612.0 * scale) as u32, (792.0 * scale) as u32);
        Ok(Bitmap {
            width,
            height,
            rgba: vec![255; (width * height * 4) as usize],
        })
    }

    /// REQ-PGE-310: a failed exact removal falls back to raster instead of aborting the redaction.
    #[test]
    fn failed_exact_removal_falls_back_to_raster() {
        let src = include_bytes!("../../fixtures/multipage.pdf");
        let failed = Err(DomainError::PdfInvalid("walker".into()));
        let (bytes, raster) =
            redact_page(src, 0, &[[10.0, 10.0, 50.0, 50.0]], BLACK, failed, white).unwrap();
        assert_eq!(raster, Some(0));
        assert_eq!(
            annowltate_pdf::page_count(&bytes).unwrap(),
            annowltate_pdf::page_count(src).unwrap()
        );
        let exact =
            redact_page(src, 0, &[[0.0; 4]], BLACK, Ok(Some(b"x".to_vec())), white).unwrap();
        assert_eq!(exact, (b"x".to_vec(), None));
    }

    /// REQ-PGE-310: an unreadable document aborts the redaction and writes nothing.
    #[test]
    fn unreadable_document_aborts_redaction() {
        let failed = Err(DomainError::PdfInvalid("load".into()));
        assert!(redact_page(b"not a pdf", 0, &[[0.0; 4]], BLACK, failed, white).is_err());
    }

    /// REQ-PGE-240: one call redacts every marked page and keeps the page count.
    #[test]
    fn all_marked_pages_are_redacted_in_one_pass() {
        let src = include_bytes!("../../fixtures/multipage.pdf");
        let pages = [
            RedactPage {
                page: 0,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
            RedactPage {
                page: 1,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
        ];
        let (bytes, _) = redact_pages(src, &pages, BLACK, |_, scale| white(scale)).unwrap();
        assert_ne!(bytes, src.to_vec());
        assert_eq!(
            annowltate_pdf::page_count(&bytes).unwrap(),
            annowltate_pdf::page_count(src).unwrap()
        );
    }

    /// REQ-PGE-240: a page that cannot be redacted fails the whole call, so no page is written.
    #[test]
    fn missing_page_fails_the_whole_redaction() {
        let src = include_bytes!("../../fixtures/multipage.pdf");
        let pages = [
            RedactPage {
                page: 0,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
            RedactPage {
                page: 999,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
        ];
        assert!(redact_pages(src, &pages, BLACK, |_, scale| white(scale)).is_err());
    }

    /// REQ-VIW-20: only PDF files are opened when dropped, in any letter case.
    #[test]
    fn only_pdf_files_are_opened_on_drop() {
        assert!(is_pdf(Path::new("/a/b.PDF")));
        assert!(is_pdf(Path::new("/a/multipage.pdf")));
        assert!(!is_pdf(Path::new("/a/notes.txt")));
        assert!(!is_pdf(Path::new("/a/pdf")));
    }

    /// REQ-VIW-10: the open dialog offers PDF files only, and every extension it lists is a PDF on drop.
    #[test]
    fn open_dialog_filters_pdf_files() {
        let (name, extensions) = pdf_filter();
        assert_eq!(name, "PDF");
        assert_eq!(extensions, ["pdf"]);
        assert!(extensions
            .iter()
            .all(|e| is_pdf(Path::new(&format!("a.{e}")))));
    }

    /// REQ-VIW-30: the first argument after the program name is the file to open at start.
    #[test]
    fn first_argument_is_the_startup_file() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert_eq!(
            startup_path(&args(&["annowltate", "/a/multipage.pdf"])),
            Some(PathBuf::from("/a/multipage.pdf"))
        );
        assert_eq!(startup_path(&args(&["annowltate"])), None);
        assert_eq!(
            startup_path(&args(&["annowltate", "--synctex-forward"])),
            None
        );
    }

    /// REQ-VIW-40
    #[test]
    fn tauri_config_declares_pdf_file_association() {
        let config: tauri::utils::config::Config =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let associations = config.bundle.file_associations.unwrap_or_default();
        assert!(associations
            .iter()
            .any(|a| a.ext.iter().any(|e| e.0 == "pdf")));
    }

    /// REQ-VIW-50: a second instance forwards the same path argument that starts the first one.
    #[test]
    fn forwarded_argument_is_the_startup_argument() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert_eq!(
            startup_path(&args(&["annowltate", "/a/second.pdf"])),
            Some(PathBuf::from("/a/second.pdf"))
        );
        assert_eq!(
            startup_path(&args(&[
                "annowltate",
                "--synctex-forward",
                "main.tex:3:0",
                "/p/main.pdf"
            ])),
            None
        );
    }

    /// REQ-VIW-35: a PDF file that the operating system opens is a path, other URLs are ignored.
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
    #[test]
    fn opened_pdf_urls_yield_pdf_paths_only() {
        let urls = [
            tauri::Url::parse("file:///a/multipage.pdf").unwrap(),
            tauri::Url::parse("file:///a/notes.txt").unwrap(),
            tauri::Url::parse("https://example.com/b.pdf").unwrap(),
        ];
        assert_eq!(opened_pdfs(&urls), [PathBuf::from("/a/multipage.pdf")]);
    }

    /// REQ-VIW-35: a file opened before the frontend is ready waits in the startup list.
    #[test]
    fn open_before_frontend_ready_is_queued() {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(dir.path());
        open_or_queue(app.handle(), PathBuf::from("/a/first.pdf"));
        open_or_queue(app.handle(), PathBuf::from("/a/second.pdf"));
        assert_eq!(
            *app.state::<App>().startup.lock().unwrap(),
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
        let mut early = crate::EARLY_OPENS.lock().unwrap();
        assert!(early.contains(&path));
        early.retain(|p| p != &path);
    }

    fn mock_app_with_state(dir: &Path) -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_app();
        let engine = PdfiumEngine::new(&pdfium_dir(app.handle())).unwrap();
        app.manage(App {
            engine: std::sync::Arc::new(engine),
            docs: Mutex::new(HashMap::new()),
            locked: Mutex::new(HashMap::new()),
            deferred: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            startup: Mutex::new(Vec::new()),
            ready: AtomicBool::new(false),
            synctex_forward: Mutex::new(None),
            settings: Mutex::new(Settings::default()),
            closed: Mutex::new(Vec::new()),
            authorized: Mutex::new(HashSet::new()),
            edits: Mutex::new(HashMap::new()),
            full_rewrite: Mutex::new(HashSet::new()),
            own_writes: Mutex::new(HashMap::new()),
            handed_off: Mutex::new(HashSet::new()),
            owners: Mutex::new(HashMap::new()),
            last_active: Mutex::new(MAIN.to_owned()),
            store: annowltate_watch::JsonSettings(dir.join("settings.json")),
            ocr_cancel: AtomicBool::new(false),
            opening: Mutex::new(()),
        });
        app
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
        assert_eq!(handle.state::<App>().docs.lock().unwrap().len(), 1);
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
        assert_eq!(handle.state::<App>().docs.lock().unwrap().len(), 1);
    }

    /// REQ-TAB-130
    #[test]
    fn detached_window_label_maps_back_to_its_document() {
        assert_eq!(detached_doc(&detached_label(DocId(7))), Some(DocId(7)));
        assert_eq!(detached_doc("main"), None);
        assert_eq!(detached_doc("doc-x"), None);
    }

    /// REQ-TAB-130
    #[test]
    fn detach_opens_a_window_only_for_an_open_document() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        annowltate_watch::atomic_write(&path, include_bytes!("../../fixtures/multipage.pdf"))
            .unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        assert!(detach_window(&handle, DocId(999)).is_err());
        let id = open_path(&handle, path).unwrap();
        detach_window(&handle, id).unwrap();
        assert!(handle.get_webview_window(&detached_label(id)).is_some());
    }

    /// REQ-VIW-311
    #[test]
    fn default_target_falls_back_to_main_when_last_active_window_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        *handle.state::<App>().last_active.lock().unwrap() = "win-9".to_owned();
        assert_eq!(super::default_target(&handle), MAIN);
    }

    /// REQ-VIW-311
    #[test]
    fn open_in_window_records_the_owner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        annowltate_watch::atomic_write(&path, include_bytes!("../../fixtures/multipage.pdf"))
            .unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        let id = open_path_in(&handle, path, "win-9").unwrap();
        assert_eq!(owner_of(&handle, id), "win-9");
        assert_eq!(docs_of(&handle, "win-9"), vec![id]);
        assert!(docs_of(&handle, MAIN).is_empty());
        handle.state::<App>().owners.lock().unwrap().remove(&id);
        assert_eq!(owner_of(&handle, id), MAIN);
    }

    /// REQ-VIW-311
    #[test]
    fn a_detached_window_opens_files_in_main_and_win_labels_are_secondary() {
        assert_eq!(open_target("doc-3"), MAIN);
        assert_eq!(open_target("win-4"), "win-4");
        assert!(is_secondary("win-4"));
        assert!(!is_secondary("doc-4"));
        assert!(!is_secondary(MAIN));
    }

    /// REQ-TAB-140
    #[test]
    fn move_hands_a_detached_document_to_the_main_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        annowltate_watch::atomic_write(&path, include_bytes!("../../fixtures/multipage.pdf"))
            .unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        let id = open_path(&handle, path).unwrap();
        detach_window(&handle, id).unwrap();
        assert!(move_to_main(&handle, &detached_label(id), id).is_err());
        tauri::WebviewWindowBuilder::new(
            &handle,
            "main",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .build()
        .unwrap();
        assert!(move_to_main(&handle, "main", id).is_err());
        assert!(move_to_main(&handle, &detached_label(DocId(999)), DocId(999)).is_err());
        move_to_main(&handle, &detached_label(id), id).unwrap();
        assert!(handle
            .state::<App>()
            .handed_off
            .lock()
            .unwrap()
            .contains(&id));
        assert!(handle.state::<App>().docs.lock().unwrap().contains_key(&id));
    }

    /// REQ-TAB-130, REQ-TAB-210
    #[test]
    fn detached_document_keeps_its_id_edits_and_path_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        annowltate_watch::atomic_write(&path, include_bytes!("../../fixtures/multipage.pdf"))
            .unwrap();
        let app = mock_app_with_state(dir.path());
        let handle = app.handle().clone();
        let id = open_path(&handle, path.clone()).unwrap();
        handle
            .state::<App>()
            .edits
            .lock()
            .unwrap()
            .entry(id)
            .or_default()
            .record(vec![0]);
        detach_window(&handle, id).unwrap();
        let info = adopt(&handle, id).unwrap();
        assert_eq!(info.id, id);
        assert!(info.pages.len() > 1);
        assert!(handle
            .state::<App>()
            .edits
            .lock()
            .unwrap()
            .get(&id)
            .is_some_and(Edits::dirty));
        assert_eq!(open_path(&handle, path).unwrap(), id);
        assert_eq!(handle.state::<App>().docs.lock().unwrap().len(), 1);
    }

    /// REQ-TAB-30
    #[test]
    fn open_file_is_found_by_path() {
        let (a, b) = (PathBuf::from("/a.pdf"), PathBuf::from("/b.pdf"));
        let open = [(DocId(1), a.as_path()), (DocId(2), b.as_path())];
        assert_eq!(doc_for_path(open, Path::new("/b.pdf")), Some(DocId(2)));
        assert_eq!(doc_for_path(open, Path::new("/c.pdf")), None);
    }

    /// REQ-TAB-170, REQ-TAB-180
    #[test]
    fn restore_opens_only_the_active_tab_and_marks_missing_files() {
        let st = |i, opened, exists| restore_status(i, 1, opened, || exists);
        assert_eq!(st(1, Some(true), true), RestoreStatus::Open);
        assert_eq!(st(1, Some(false), false), RestoreStatus::Missing);
        assert_eq!(st(0, None, true), RestoreStatus::Pending);
        assert_eq!(st(2, None, false), RestoreStatus::Missing);
    }

    /// REQ-TAB-75
    #[test]
    fn session_tab_without_name_loads_and_name_round_trips() {
        let old: SessionTab = serde_json::from_str(
            r#"{"path":"/a.pdf","group":null,"pinned":false,"page":2,"zoom":1.0}"#,
        )
        .unwrap();
        assert_eq!(old.name, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("name"));
        let named = SessionTab {
            name: Some("Intro".into()),
            ..old
        };
        let json = serde_json::to_string(&named).unwrap();
        assert_eq!(serde_json::from_str::<SessionTab>(&json).unwrap(), named);
    }

    /// REQ-TAB-160
    #[test]
    fn restore_drops_duplicate_paths_and_keeps_the_active_tab() {
        let tab = |p: &str, page| annowltate_domain::SessionTab {
            path: p.into(),
            group: None,
            pinned: false,
            page,
            zoom: 1.0,
            name: None,
        };
        let tabs = vec![tab("/a.pdf", 1), tab("/b.pdf", 2), tab("/a.pdf", 3)];
        let (kept, active) = dedup_session_tabs(tabs.clone(), Some(2));
        assert_eq!(kept, vec![tab("/a.pdf", 1), tab("/b.pdf", 2)]);
        assert_eq!(active, Some(0));
        assert_eq!(dedup_session_tabs(tabs, Some(9)).1, None);
    }

    /// REQ-TAB-161, REQ-TAB-162
    #[test]
    fn ask_is_offered_only_at_start_with_a_last_session_and_no_file() {
        assert!(offer_restore(SessionStart::Ask, true, true));
        assert!(!offer_restore(SessionStart::Restore, true, true));
        assert!(!offer_restore(SessionStart::Empty, true, true));
        assert!(!offer_restore(SessionStart::Ask, false, true));
        assert!(!offer_restore(SessionStart::Ask, true, false));
    }

    /// REQ-TAB-166
    #[test]
    fn last_session_is_replaced_only_by_a_session_with_tabs() {
        let tab = |p: &str| annowltate_domain::SessionTab {
            path: p.into(),
            group: None,
            pinned: false,
            page: 0,
            zoom: 1.0,
            name: None,
        };
        let kept = Session {
            tabs: vec![tab("/a.pdf")],
            groups: vec![],
            active: Some(0),
        };
        let mut last = kept.clone();
        remember_session(&mut last, &Session::default());
        assert_eq!(last, kept);
        let next = Session {
            tabs: vec![tab("/b.pdf")],
            groups: vec![],
            active: Some(0),
        };
        remember_session(&mut last, &next);
        assert_eq!(last, next);
    }

    /// REQ-TAB-114
    #[test]
    fn saved_groups_are_replaced_by_id_and_taken_once() {
        let saved = |id: &str, path: &str| Session {
            tabs: vec![annowltate_domain::SessionTab {
                path: path.into(),
                group: Some(id.into()),
                pinned: false,
                page: 0,
                zoom: 1.0,
                name: None,
            }],
            groups: vec![SessionGroup {
                id: id.into(),
                name: id.into(),
                color: "#f00".into(),
                collapsed: false,
            }],
            active: None,
        };
        let mut list = Vec::new();
        use annowltate_domain::SessionGroup;
        store_saved_group(&mut list, saved("g", "/a.pdf"));
        store_saved_group(&mut list, saved("g", "/b.pdf"));
        store_saved_group(&mut list, saved("h", "/c.pdf"));
        store_saved_group(&mut list, Session::default());
        assert_eq!(list.len(), 2);
        assert_eq!(
            take_saved_group(&mut list, "g").unwrap().tabs[0].path,
            "/b.pdf"
        );
        assert!(take_saved_group(&mut list, "g").is_none());
        assert_eq!(list.len(), 1);
    }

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
    fn custom_button_label_maps_to_its_index() {
        use tauri_plugin_dialog::MessageDialogResult as R;
        let labels = ["Open".to_owned(), "Always".to_owned(), "Cancel".to_owned()];
        assert_eq!(dialog_choice(R::Custom("Open".into()), &labels), Some(0));
        assert_eq!(dialog_choice(R::Custom("Always".into()), &labels), Some(1));
        assert_eq!(dialog_choice(R::Custom("Cancel".into()), &labels), Some(2));
        assert_eq!(dialog_choice(R::Yes, &labels), Some(0));
        assert_eq!(dialog_choice(R::Cancel, &labels), None);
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

    /// REQ-NFR-120: only paths picked this session or listed as recent are usable.
    #[test]
    fn only_picked_or_recent_paths_are_authorized() {
        let mut session = HashSet::new();
        let mut settings = Settings::default();
        settings.touch("/docs/recent.pdf");
        settings.session.tabs.push(SessionTab {
            path: "/docs/tab.pdf".into(),
            group: None,
            pinned: false,
            page: 0,
            zoom: 1.0,
            name: None,
        });
        assert!(is_authorized(
            &session,
            &settings,
            Path::new("/docs/tab.pdf")
        ));
        let picked = Path::new("/docs/picked.pdf");
        assert!(!is_authorized(&session, &settings, picked));
        session.insert(picked.to_path_buf());
        assert!(is_authorized(&session, &settings, picked));
        assert!(is_authorized(
            &session,
            &settings,
            Path::new("/docs/recent.pdf")
        ));
        assert!(!is_authorized(
            &session,
            &settings,
            Path::new("/etc/passwd")
        ));
        assert_eq!(DomainError::PathNotAuthorized.code(), "file.not_authorized");
    }

    /// REQ-NFR-120: a new file is written only after its path is granted.
    #[test]
    fn new_file_writes_need_a_grant() {
        let scratch = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(scratch.path());
        let handle = app.handle();
        let path = scratch.path().join("out.pdf");
        assert_eq!(
            write_new(handle, &path, b"x").unwrap_err().code,
            "file.not_authorized"
        );
        assert!(!annowltate_watch::path_exists(&path));
        authorize(handle, &path);
        write_new(handle, &path, b"x").unwrap();
        assert_eq!(FsSource.read_all(&path).unwrap(), b"x");
    }

    /// REQ-NFR-120: a SyncTeX companion is read only for an authorized PDF.
    #[test]
    fn synctex_companion_needs_its_pdf_grant() {
        let scratch = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(scratch.path());
        let handle = app.handle();
        let pdf = scratch.path().join("main.pdf");
        annowltate_watch::atomic_write(&pdf, b"%PDF-1.4").unwrap();
        annowltate_watch::atomic_write(&scratch.path().join("main.synctex"), b"data").unwrap();
        assert_eq!(
            crate::synctex::read_synctex(handle, &pdf).unwrap_err().code,
            "file.not_authorized"
        );
        authorize(handle, &pdf);
        assert_eq!(crate::synctex::read_synctex(handle, &pdf).unwrap(), b"data");
    }

    /// REQ-NFR-120: a source file outside the PDF folder needs a grant for forward and inverse search.
    #[test]
    fn synctex_source_outside_pdf_folder_needs_a_grant() {
        let scratch = tempfile::tempdir().unwrap();
        let app = mock_app_with_state(scratch.path());
        let handle = app.handle();
        annowltate_watch::atomic_write(&scratch.path().join("main.pdf"), b"%PDF-1.4").unwrap();
        let pdf = annowltate_watch::existing_file(&scratch.path().join("main.pdf")).unwrap();
        let near = pdf.with_file_name("main.tex");
        let far = std::env::temp_dir().join("elsewhere").join("main.tex");
        assert!(crate::synctex::require_source_access(handle, &pdf, &near).is_ok());
        assert_eq!(
            crate::synctex::require_source_access(handle, &pdf, &far)
                .unwrap_err()
                .code,
            "file.not_authorized"
        );
        authorize(handle, &far);
        assert!(crate::synctex::require_source_access(handle, &pdf, &far).is_ok());
    }

    fn is_namespace_dot_snake(code: &str) -> bool {
        let Some((namespace, rest)) = code.split_once('.') else {
            return false;
        };
        let lower = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase());
        lower(namespace) && rest.split('_').all(lower)
    }

    /// REQ-NFR-120: every IpcError code literal in the production code follows the error code rule.
    #[test]
    fn ipc_error_literals_are_namespace_dot_snake_case() {
        let mut checked = 0;
        for source in [include_str!("main.rs"), include_str!("synctex.rs")] {
            let production = source.split("#[cfg(test)]").next().unwrap();
            for code in production
                .split("code: \"")
                .skip(1)
                .filter_map(|s| s.split('"').next())
            {
                assert!(is_namespace_dot_snake(code), "{code}");
                checked += 1;
            }
        }
        assert!(checked >= 10, "{checked}");
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_keeps_saved_geometry_on_a_monitor() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(
            super::fit_window([100, 50, 800, 600], &[main]),
            Some([100, 50, 800, 600])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_moves_a_partly_off_screen_window_inside() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(
            super::fit_window([1500, 900, 800, 600], &[main]),
            Some([1120, 480, 800, 600])
        );
        assert_eq!(
            super::fit_window([-300, -40, 800, 600], &[main]),
            Some([0, 0, 800, 600])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_uses_the_monitor_with_most_overlap() {
        let left = [0, 0, 1920, 1080];
        let right = [1920, 0, 2560, 1440];
        assert_eq!(
            super::fit_window([2000, 100, 800, 600], &[left, right]),
            Some([2000, 100, 800, 600])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_shrinks_a_window_larger_than_its_monitor() {
        let small = [0, 0, 1280, 720];
        assert_eq!(
            super::fit_window([0, 0, 2000, 1200], &[small]),
            Some([0, 0, 1280, 720])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_falls_back_when_the_window_is_off_screen() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(super::fit_window([5000, 5000, 800, 600], &[main]), None);
        assert_eq!(super::fit_window([100, 100, 800, 600], &[]), None);
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_ignores_implausibly_small_saved_sizes() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(super::fit_window([100, 100, 150, 600], &[main]), None);
    }
}
