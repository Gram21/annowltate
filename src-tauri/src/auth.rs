use crate::docs::open_new;
use crate::state::{lock_or_recover, App, IpcError};
use annowltate_domain::{DocId, DomainError, Settings};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Runtime};

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(crate) fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// REQ-VIW-30
pub(crate) fn startup_path(args: &[String]) -> Option<PathBuf> {
    args.get(1)
        .filter(|a| a.as_str() != "--synctex-forward")
        .map(PathBuf::from)
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
pub(crate) fn opened_pdfs(urls: &[tauri::Url]) -> Vec<PathBuf> {
    urls.iter()
        .filter_map(|u| u.to_file_path().ok())
        .filter(|p| is_pdf(p))
        .collect()
}

/// REQ-NFR-120: a path is usable when the user picked it this session, or it is a recent-files entry or a saved session tab.
pub(crate) fn is_authorized(session: &HashSet<PathBuf>, settings: &Settings, path: &Path) -> bool {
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

pub(crate) fn authorize<R: Runtime>(app: &AppHandle<R>, path: &Path) {
    lock_or_recover(&app.state::<App>().authorized).insert(path.to_path_buf());
}

pub(crate) fn require_authorized<R: Runtime>(
    app: &AppHandle<R>,
    path: &Path,
) -> Result<(), IpcError> {
    let state = app.state::<App>();
    let session = lock_or_recover(&state.authorized);
    let settings = state.settings();
    if is_authorized(&session, &settings, path) {
        Ok(())
    } else {
        Err(DomainError::PathNotAuthorized.into())
    }
}

pub(crate) fn write_new<R: Runtime>(
    app: &AppHandle<R>,
    path: &Path,
    bytes: &[u8],
) -> Result<(), IpcError> {
    require_authorized(app, path)?;
    annowltate_watch::atomic_write(path, bytes).map_err(|e| IpcError {
        code: "file.unwritable",
        detail: e.to_string(),
    })
}

pub(crate) fn write_file(
    app: &AppHandle,
    id: DocId,
    path: &Path,
    bytes: &[u8],
) -> Result<(), IpcError> {
    require_authorized(app, path)?;
    if let Some(watch) = app.state::<App>().doc_watch(id) {
        watch.mark_own_write(bytes);
    }
    write_new(app, path, bytes)
}

pub(crate) fn save_and_open(
    app: &AppHandle,
    path: PathBuf,
    bytes: &[u8],
    target: &str,
) -> Result<(), IpcError> {
    authorize(app, &path);
    write_new(app, &path, bytes)?;
    let _ = open_new(app, path, target);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::mock_app_with_state;
    use annowltate_domain::{SessionTab, SourceFiles};
    use annowltate_watch::FsSource;

    /// REQ-VIW-20: only PDF files are opened when dropped, in any letter case.
    #[test]
    fn only_pdf_files_are_opened_on_drop() {
        assert!(is_pdf(Path::new("/a/b.PDF")));
        assert!(is_pdf(Path::new("/a/multipage.pdf")));
        assert!(!is_pdf(Path::new("/a/notes.txt")));
        assert!(!is_pdf(Path::new("/a/pdf")));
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
}
