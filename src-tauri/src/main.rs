#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use annowltate_domain::SettingsStore;
use annowltate_pdf::PdfiumEngine;
use annowltate_watch::JsonSettings;
use std::collections::HashMap;
use tauri::{DragDropEvent, Emitter, Manager, WindowEvent};

mod annotations;
mod auth;
mod compliance;
mod dialogs;
mod docs;
mod edits;
mod forms;
mod menu;
mod ocr;
mod ocr_components;
mod pages;
mod protocol;
mod session;
mod settings;
mod state;
mod synctex;
mod updates;
mod windows;

use auth::{is_pdf, startup_path};
use docs::{discard_doc, open_or_queue, open_path_in, take_early_opens};
use state::{lock_or_recover, pdfium_dir, App, MAIN};
use windows::{
    default_target, detached_doc, docs_of, has_unsaved, has_unsaved_in, is_secondary,
    remember_window, restore_window,
};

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
            protocol::handle_tile_request(
                ctx.app_handle().clone(),
                request.uri().path().to_string(),
                responder,
            );
        })
        .invoke_handler(tauri::generate_handler![
            docs::doc_open,
            docs::doc_unlock,
            docs::doc_close,
            annotations::doc_links,
            annotations::doc_outline,
            annotations::doc_markup,
            annotations::doc_annotate,
            annotations::doc_annotation_remove,
            compliance::doc_signed,
            annotations::doc_annotation_move,
            annotations::doc_annotation_resize,
            annotations::doc_annotations,
            annotations::doc_annotation_delete,
            annotations::doc_annotation_contents,
            annotations::doc_annotation_reply,
            annotations::doc_annotation_style,
            ocr::doc_ocr,
            ocr::ocr_cancel,
            ocr::ocr_languages,
            ocr_components::components_status,
            ocr_components::components_install,
            ocr_components::components_remove,
            ocr_components::components_cancel,
            annotations::sig_list,
            annotations::sig_add,
            annotations::sig_remove,
            annotations::doc_place_signature,
            compliance::doc_metadata,
            compliance::doc_properties,
            compliance::doc_xmp,
            compliance::doc_redact,
            forms::doc_form_fields,
            forms::doc_form_set,
            forms::doc_form_reset,
            forms::doc_form_flatten,
            compliance::doc_set_metadata,
            compliance::doc_pdfa_check,
            compliance::doc_pdfa_convert,
            docs::doc_undo,
            docs::doc_redo,
            docs::doc_save,
            docs::doc_save_as,
            settings::settings_export,
            annotations::doc_char_at,
            annotations::doc_text_span,
            annotations::doc_text_words,
            annotations::doc_unit_bounds,
            annotations::doc_markup_rects,
            annotations::doc_text_rects,
            settings::app_print,
            settings::app_quit,
            pages::doc_page_edit,
            pages::doc_pages_delete,
            pages::doc_pages_move,
            pages::doc_pages_insert_blank,
            pages::doc_pages_insert_files,
            pages::files_merge,
            pages::doc_pages_extract,
            pages::doc_pages_split,
            session::tab_reopen,
            settings::recent_list,
            settings::recent_open,
            settings::doc_view,
            settings::doc_set_view,
            annotations::doc_search,
            session::session_save,
            session::group_save,
            session::group_saved_list,
            session::group_saved_open,
            session::group_saved_delete,
            settings::author_get,
            settings::author_set,
            settings::language_get,
            settings::language_set,
            settings::menu_set,
            session::session_start_get,
            session::session_start_set,
            session::session_restore_last,
            session::session_ask_pending,
            settings::settle_get,
            settings::settle_set,
            docs::doc_live_set,
            docs::doc_reload_disk,
            synctex::synctex_inverse,
            synctex::synctex_editor_get,
            synctex::synctex_editor_set,
            settings::open_uri,
            updates::update_release_notes,
            session::app_ready,
            session::tab_load,
            session::tab_relocate,
            windows::tab_detach,
            windows::window_new,
            windows::tab_adopt,
            windows::tab_move
        ])
        .on_window_event(|window, event| {
            remember_window(window, event);
            if let WindowEvent::Focused(true) = event {
                if detached_doc(window.label()).is_none() {
                    *lock_or_recover(&window.state::<App>().last_active) =
                        window.label().to_owned();
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let dirty = match detached_doc(window.label()) {
                    Some(id) => window.state::<App>().is_dirty(id),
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
                    if !window.state::<App>().registry().handed_off.remove(&id) {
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
            if let Some(w) = app.get_webview_window(MAIN) {
                restore_window(&w, settings.window, settings.window_maximized);
            }
            let args: Vec<String> = std::env::args().collect();
            let mut startup: Vec<_> = startup_path(&args).into_iter().collect();
            startup.extend(take_early_opens());
            let synctex_forward = synctex::forward_request(&args);
            app.manage(App::new(engine, store, settings, startup, synctex_forward));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building annowltate")
        .run(|_app, event| match event {
            #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
            tauri::RunEvent::Opened { urls } => {
                for p in auth::opened_pdfs(&urls) {
                    open_or_queue(_app, p);
                }
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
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

    fn is_namespace_dot_snake(code: &str) -> bool {
        let Some((namespace, rest)) = code.split_once('.') else {
            return false;
        };
        let lower = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase());
        lower(namespace) && rest.split('_').all(lower)
    }

    /// REQ-NFR-120: every IpcError code literal in the production code follows the error code rule.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn ipc_error_literals_are_namespace_dot_snake_case() {
        let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&src_dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "rs"))
            .collect();
        files.sort();
        assert!(
            files.len() >= 15,
            "expected split modules, got {}",
            files.len()
        );
        let mut checked = 0;
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            let production = source.split("#[cfg(test)]").next().unwrap();
            for code in production
                .split("code: \"")
                .skip(1)
                .filter_map(|s| s.split('"').next())
            {
                assert!(is_namespace_dot_snake(code), "{}: {code}", file.display());
                checked += 1;
            }
        }
        assert!(checked >= 15, "{checked}");
    }
}
