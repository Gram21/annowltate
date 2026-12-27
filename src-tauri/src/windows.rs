use crate::docs::{emit_dirty, reopen};
use crate::edits::Edits;
use crate::state::{
    lock_or_recover, App, IpcError, DETACHED_PREFIX, MAIN, WINDOW_DEFAULT_SIZE, WINDOW_PREFIX,
};
use annowltate_domain::{DocId, DocInfo, DomainError, PdfEngine, SettingsStore};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, Runtime, WindowEvent};

pub(crate) fn is_secondary(label: &str) -> bool {
    label.starts_with(WINDOW_PREFIX)
}

pub(crate) fn detached_label(id: DocId) -> String {
    format!("{DETACHED_PREFIX}{}", id.0)
}

pub(crate) fn detached_doc(label: &str) -> Option<DocId> {
    label.strip_prefix(DETACHED_PREFIX)?.parse().ok().map(DocId)
}

/// REQ-VIW-311: a window with a tab bar. A detached document window is not one.
pub(crate) fn open_target(label: &str) -> &str {
    if detached_doc(label).is_some() {
        MAIN
    } else {
        label
    }
}

pub(crate) fn default_target<R: Runtime>(app: &AppHandle<R>) -> String {
    let last = lock_or_recover(&app.state::<App>().last_active).clone();
    if app.get_webview_window(&last).is_some() {
        last
    } else {
        MAIN.to_owned()
    }
}

pub(crate) fn doc_target<R: Runtime>(app: &AppHandle<R>, id: DocId) -> String {
    open_target(&owner_of(app, id)).to_owned()
}

pub(crate) fn set_owner<R: Runtime>(app: &AppHandle<R>, id: DocId, window: &str) {
    app.state::<App>()
        .registry()
        .owners
        .insert(id, window.to_owned());
}

pub(crate) fn owner_of<R: Runtime>(app: &AppHandle<R>, id: DocId) -> String {
    app.state::<App>()
        .registry()
        .owners
        .get(&id)
        .cloned()
        .unwrap_or_else(|| MAIN.to_owned())
}

pub(crate) fn docs_of<R: Runtime>(app: &AppHandle<R>, window: &str) -> Vec<DocId> {
    app.state::<App>()
        .registry()
        .owners
        .iter()
        .filter(|(_, w)| w.as_str() == window)
        .map(|(id, _)| *id)
        .collect()
}

pub(crate) fn has_unsaved_in<R: Runtime>(app: &AppHandle<R>, window: &str) -> bool {
    let state = app.state::<App>();
    let reg = state.registry();
    reg.owners
        .iter()
        .filter(|(_, w)| w.as_str() == window)
        .any(|(id, _)| reg.edits.get(id).is_some_and(Edits::dirty))
}

pub(crate) fn has_unsaved<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<App>()
        .registry()
        .edits
        .values()
        .any(Edits::dirty)
}

pub(crate) fn build_window<R: Runtime>(
    app: &AppHandle<R>,
    label: impl Into<String>,
) -> Result<(), IpcError> {
    tauri::WebviewWindowBuilder::new(
        app,
        label.into(),
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("annowltate")
    .inner_size(WINDOW_DEFAULT_SIZE.0, WINDOW_DEFAULT_SIZE.1)
    .build()
    .map(|_| ())
    .map_err(|e| IpcError {
        code: "window.failed",
        detail: e.to_string(),
    })
}

pub(crate) fn detach_window<R: Runtime>(app: &AppHandle<R>, id: DocId) -> Result<(), IpcError> {
    if !app.state::<App>().has_doc(id) {
        return Err(DomainError::UnknownDoc.into());
    }
    let prev_owner = owner_of(app, id);
    let label = detached_label(id);
    set_owner(app, id, &label);
    if let Err(e) = build_window(app, label) {
        set_owner(app, id, &prev_owner);
        return Err(e);
    }
    Ok(())
}

/// REQ-VIW-311
#[tauri::command]
pub async fn window_new(app: AppHandle) -> Result<(), IpcError> {
    let n = app.state::<App>().next_id.fetch_add(1, Ordering::Relaxed);
    build_window(&app, format!("{WINDOW_PREFIX}{n}"))
}

#[tauri::command]
pub async fn tab_detach(app: AppHandle, doc: u64) -> Result<(), IpcError> {
    detach_window(&app, DocId(doc))
}

/// REQ-TAB-140
pub(crate) fn move_to_main<R: Runtime>(
    app: &AppHandle<R>,
    source: &str,
    id: DocId,
) -> Result<(), IpcError> {
    let failed = |detail: &str| IpcError {
        code: "window.failed",
        detail: detail.into(),
    };
    let state = app.state::<App>();
    if detached_doc(source) != Some(id) || !state.has_doc(id) {
        return Err(DomainError::UnknownDoc.into());
    }
    let (Some(window), Some(_)) = (app.get_webview_window(source), app.get_webview_window(MAIN))
    else {
        return Err(failed("main window missing"));
    };
    state.registry().handed_off.insert(id);
    if let Err(e) = window.destroy() {
        state.registry().handed_off.remove(&id);
        return Err(failed(&e.to_string()));
    }
    set_owner(app, id, MAIN);
    let _ = app.emit_to(MAIN, "tab:incoming", id.0);
    Ok(())
}

#[tauri::command]
pub fn tab_move(window: tauri::WebviewWindow, app: AppHandle, doc: u64) -> Result<(), IpcError> {
    move_to_main(&app, window.label(), DocId(doc))
}

pub(crate) fn adopt<R: Runtime>(app: &AppHandle<R>, id: DocId) -> Result<DocInfo, IpcError> {
    let bytes = app.state::<App>().engine.save(id)?;
    let info = reopen(app, id, bytes)?;
    emit_dirty(app, id);
    Ok(info)
}

#[tauri::command]
pub fn tab_adopt(app: AppHandle, doc: u64) -> Result<DocInfo, IpcError> {
    adopt(&app, DocId(doc))
}

pub(crate) fn remember_window(window: &tauri::Window, event: &WindowEvent) {
    if window.label() != MAIN {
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
            let mut settings = state.settings();
            settings.window_maximized = maximized;
            if maximized {
                return;
            }
            if let (Ok(p), Ok(s)) = (window.outer_position(), window.outer_size()) {
                settings.window = Some([p.x, p.y, s.width as i32, s.height as i32]);
            }
        }
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
            let snapshot = state.settings().clone();
            let _ = state.store.save(&snapshot);
        }
        _ => {}
    }
}

pub(crate) fn restore_window(
    window: &tauri::WebviewWindow,
    saved: Option<[i32; 4]>,
    maximized: bool,
) {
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

pub(crate) fn fit_window(saved: [i32; 4], monitors: &[[i32; 4]]) -> Option<[i32; 4]> {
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
    use super::*;
    use crate::docs::{open_path, open_path_in};
    use crate::state::mock_app_with_state;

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
        *lock_or_recover(&handle.state::<App>().last_active) = "win-9".to_owned();
        assert_eq!(default_target(&handle), MAIN);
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
        handle.state::<App>().registry().owners.remove(&id);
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
            MAIN,
            tauri::WebviewUrl::App("index.html".into()),
        )
        .build()
        .unwrap();
        assert!(move_to_main(&handle, MAIN, id).is_err());
        assert!(move_to_main(&handle, &detached_label(DocId(999)), DocId(999)).is_err());
        move_to_main(&handle, &detached_label(id), id).unwrap();
        assert!(handle.state::<App>().registry().handed_off.contains(&id));
        assert!(handle.state::<App>().has_doc(id));
        assert_eq!(owner_of(&handle, id), MAIN);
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
            .registry()
            .edits
            .entry(id)
            .or_default()
            .record(vec![0]);
        detach_window(&handle, id).unwrap();
        let info = adopt(&handle, id).unwrap();
        assert_eq!(info.id, id);
        assert!(info.pages.len() > 1);
        assert!(handle.state::<App>().is_dirty(id));
        assert_eq!(open_path(&handle, path).unwrap(), id);
        assert_eq!(handle.state::<App>().registry().docs.len(), 1);
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_keeps_saved_geometry_on_a_monitor() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(
            fit_window([100, 50, 800, 600], &[main]),
            Some([100, 50, 800, 600])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_moves_a_partly_off_screen_window_inside() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(
            fit_window([1500, 900, 800, 600], &[main]),
            Some([1120, 480, 800, 600])
        );
        assert_eq!(
            fit_window([-300, -40, 800, 600], &[main]),
            Some([0, 0, 800, 600])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_uses_the_monitor_with_most_overlap() {
        let left = [0, 0, 1920, 1080];
        let right = [1920, 0, 2560, 1440];
        assert_eq!(
            fit_window([2000, 100, 800, 600], &[left, right]),
            Some([2000, 100, 800, 600])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_shrinks_a_window_larger_than_its_monitor() {
        let small = [0, 0, 1280, 720];
        assert_eq!(
            fit_window([0, 0, 2000, 1200], &[small]),
            Some([0, 0, 1280, 720])
        );
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_falls_back_when_the_window_is_off_screen() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(fit_window([5000, 5000, 800, 600], &[main]), None);
        assert_eq!(fit_window([100, 100, 800, 600], &[]), None);
    }

    /// REQ-PLT-140
    #[test]
    fn fit_window_ignores_implausibly_small_saved_sizes() {
        let main = [0, 0, 1920, 1080];
        assert_eq!(fit_window([100, 100, 150, 600], &[main]), None);
    }
}
