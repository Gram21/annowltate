use crate::auth::{authorize, file_name};
use crate::dialogs::{on_dialog, pdf_dialog};
use crate::docs::{open_doc, open_path, open_path_in, report_open};
use crate::state::{lock_or_recover, App, IpcError, TAB_NAME_MAX, ZOOM_MAX, ZOOM_MIN};
use crate::synctex;
use crate::windows::open_target;
use annowltate_domain::{
    DocId, DomainError, Session, SessionGroup, SessionStart, SessionTab, Settings,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};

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
pub struct RestoredTab {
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
pub struct SessionRestore {
    tabs: Vec<RestoredTab>,
    groups: Vec<SessionGroup>,
    active: Option<u64>,
}

fn dedup_session_tabs(
    tabs: Vec<SessionTab>,
    active: Option<usize>,
) -> (Vec<SessionTab>, Option<usize>) {
    let active_path = active.and_then(|i| tabs.get(i)).map(|t| t.path.clone());
    let mut kept: Vec<SessionTab> = Vec::new();
    for t in tabs {
        if !kept.iter().any(|k| k.path == t.path) {
            kept.push(t);
        }
    }
    let active = active_path.and_then(|p| kept.iter().position(|k| k.path == p));
    (kept, active)
}

fn offer_restore(mode: SessionStart, has_last: bool, no_file_open: bool) -> bool {
    mode == SessionStart::Ask && has_last && no_file_open
}

fn remember_session(last: &mut Session, now: &Session) {
    if !now.tabs.is_empty() {
        *last = now.clone();
    }
}

fn restore_session(app: &AppHandle, session: Session) -> Option<SessionRestore> {
    if session.tabs.is_empty() {
        return None;
    }
    let (tabs, active) = dedup_session_tabs(session.tabs, session.active);
    let n = tabs.len();
    let active = active.unwrap_or(n - 1);
    let state = app.state::<App>();
    let mut restored = SessionRestore {
        tabs: Vec::new(),
        groups: session.groups,
        active: None,
    };
    for (i, t) in tabs.iter().enumerate() {
        let path = PathBuf::from(&t.path);
        if i != active && state.doc_by_path(&path).is_some() {
            continue;
        }
        let (id, opened) = if i == active {
            match open_path(app, path.clone()) {
                Ok(id) => (id, Some(true)),
                Err(_) => (state.new_doc_id(), Some(false)),
            }
        } else {
            (state.new_doc_id(), None)
        };
        let status = restore_status(i, active, opened, || {
            annowltate_watch::existing_file(&path).is_some()
        });
        if status != RestoreStatus::Open {
            state.registry().deferred.insert(id, path.clone());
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
pub fn app_ready(app: AppHandle) -> Option<SessionRestore> {
    let state = app.state::<App>();
    let forward = lock_or_recover(&state.synctex_forward).take();
    let forwarded = forward.is_some();
    if let Some(req) = forward {
        synctex::forward_or_notify(&app, req);
    }
    let paths = {
        let mut startup = lock_or_recover(&state.startup);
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
            let settings = state.settings();
            (settings.session_start, settings.session.clone())
        };
        match mode {
            SessionStart::Restore => restore_session(&app, session),
            SessionStart::Ask | SessionStart::Empty => None,
        }
    }
}

#[tauri::command]
pub fn session_ask_pending(app: AppHandle) -> bool {
    let state = app.state::<App>();
    let (mode, has_last) = {
        let settings = state.settings();
        (
            settings.session_start,
            !settings.last_session.tabs.is_empty(),
        )
    };
    let no_file_open = state.registry().docs.is_empty();
    offer_restore(mode, has_last, no_file_open)
}

#[tauri::command]
pub fn session_restore_last(app: AppHandle) -> Option<SessionRestore> {
    let session = app.state::<App>().settings().last_session.clone();
    restore_session(&app, session)
}

fn load_deferred(app: &AppHandle, id: DocId, path: PathBuf) -> Result<(), IpcError> {
    let state = app.state::<App>();
    match open_doc(app, id, &path, None) {
        Ok(()) => {
            state.registry().deferred.remove(&id);
            Ok(())
        }
        Err(e) if e.code == DomainError::PasswordRequired.code() => {
            state.registry().deferred.remove(&id);
            report_open(app, id, path, e);
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub fn tab_load(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    let id = DocId(doc);
    let path = app
        .state::<App>()
        .registry()
        .deferred
        .get(&id)
        .cloned()
        .ok_or(DomainError::UnknownDoc)?;
    load_deferred(&app, id, path)
}

#[tauri::command]
pub async fn tab_relocate(app: AppHandle, doc: u64) -> Result<bool, IpcError> {
    let id = DocId(doc);
    if !app.state::<App>().registry().deferred.contains_key(&id) {
        return Err(DomainError::UnknownDoc.into());
    }
    let picked = on_dialog(&app, |a| pdf_dialog(&a).blocking_pick_file()).await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    let path = annowltate_watch::existing_file(&path).unwrap_or(path);
    authorize(&app, &path);
    let state = app.state::<App>();
    let _opening = lock_or_recover(&state.opening);
    if let Some(other) = state.doc_by_path(&path) {
        let _ = app.emit("doc:focus", serde_json::json!({ "doc": other.0 }));
        return Ok(false);
    }
    load_deferred(&app, id, path).map(|()| true)
}

#[tauri::command]
pub fn tab_reopen(app: AppHandle, window: tauri::WebviewWindow) -> Result<Option<u64>, IpcError> {
    let path = lock_or_recover(&app.state::<App>().closed).pop();
    path.map(|p| open_path_in(&app, p, open_target(window.label())).map(|id| id.0))
        .transpose()
}

#[derive(Deserialize)]
pub struct SessionTabIn {
    doc: u64,
    group: Option<String>,
    pinned: bool,
    page: u32,
    zoom: f32,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
pub struct SessionIn {
    tabs: Vec<SessionTabIn>,
    groups: Vec<SessionGroup>,
    active: Option<u64>,
}

fn resolve_tab_paths(state: &App, tabs: &[SessionTabIn]) -> HashMap<u64, PathBuf> {
    let reg = state.registry();
    let mut paths = HashMap::with_capacity(tabs.len());
    for t in tabs {
        let id = DocId(t.doc);
        if let Some(p) = reg
            .docs
            .get(&id)
            .map(|e| e.path.clone())
            .or_else(|| reg.deferred.get(&id).cloned())
        {
            paths.insert(t.doc, p);
        }
    }
    paths
}

fn session_from(
    paths: &HashMap<u64, PathBuf>,
    settings: &mut Settings,
    session: SessionIn,
) -> Session {
    let mut tabs = Vec::new();
    let mut active = None;
    for t in session.tabs {
        let Some(path) = paths.get(&t.doc) else {
            continue;
        };
        let path = path.to_string_lossy().into_owned();
        let zoom = t.zoom.clamp(ZOOM_MIN, ZOOM_MAX);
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
pub fn session_save(app: AppHandle, session: SessionIn) {
    let state = app.state::<App>();
    let paths = resolve_tab_paths(&state, &session.tabs);
    state.save_settings_best_effort(|settings| {
        let built = session_from(&paths, settings, session);
        let Settings {
            session: current,
            last_session,
            ..
        } = settings;
        *current = built;
        remember_session(last_session, current);
    });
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
pub fn group_save(app: AppHandle, session: SessionIn) {
    let state = app.state::<App>();
    let paths = resolve_tab_paths(&state, &session.tabs);
    state.save_settings_best_effort(|settings| {
        let group = session_from(&paths, settings, session);
        store_saved_group(&mut settings.saved_groups, group);
    });
}

#[derive(Serialize)]
pub struct SavedGroupInfo {
    id: String,
    name: String,
    color: String,
    count: usize,
}

#[tauri::command]
pub fn group_saved_list(app: AppHandle) -> Vec<SavedGroupInfo> {
    let state = app.state::<App>();
    let settings = state.settings();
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
pub fn group_saved_open(app: AppHandle, id: String) -> Option<SessionRestore> {
    let session = app
        .state::<App>()
        .save_settings_best_effort(|settings| take_saved_group(&mut settings.saved_groups, &id))?;
    restore_session(&app, session)
}

#[tauri::command]
pub fn group_saved_delete(app: AppHandle, id: String) {
    app.state::<App>().save_settings_best_effort(|settings| {
        take_saved_group(&mut settings.saved_groups, &id);
    });
}

#[tauri::command]
pub fn session_start_get(app: AppHandle) -> SessionStart {
    app.state::<App>().settings().session_start
}

#[tauri::command]
pub fn session_start_set(app: AppHandle, mode: SessionStart) -> Result<(), IpcError> {
    Ok(app
        .state::<App>()
        .update_settings(|settings| settings.session_start = mode)?)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let tab = |p: &str, page| SessionTab {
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
        let tab = |p: &str| SessionTab {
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
            tabs: vec![SessionTab {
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
}
