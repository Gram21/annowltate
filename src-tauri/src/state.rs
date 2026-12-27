use crate::edits::Edits;
use crate::synctex;
use annowltate_domain::{DocId, DomainError, Settings, SettingsStore};
use annowltate_pdf::PdfiumEngine;
use annowltate_watch::{path_exists, FileWatch, JsonSettings};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Manager, Runtime};

pub(crate) const MAIN: &str = "main";
pub(crate) const WINDOW_PREFIX: &str = "win-";
pub(crate) const DETACHED_PREFIX: &str = "doc-";
pub(crate) const WINDOW_DEFAULT_SIZE: (f64, f64) = (1100.0, 800.0);
pub(crate) const ZOOM_MIN: f32 = 0.05;
pub(crate) const ZOOM_MAX: f32 = 16.0;
pub(crate) const STROKE_MIN: f32 = 0.5;
pub(crate) const STROKE_MAX: f32 = 40.0;
pub(crate) const OPACITY_MIN: f32 = 0.0;
pub(crate) const OPACITY_MAX: f32 = 1.0;
pub(crate) const TAB_NAME_MAX: usize = 200;
pub(crate) const AUTHOR_MAX: usize = 100;
pub(crate) const LANGUAGE_MAX: usize = 35;
pub(crate) const SIGNATURE_MAX_B64: usize = 3_000_000;

pub(crate) fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) async fn run_blocking<T, F>(f: F) -> Result<T, IpcError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, IpcError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| IpcError {
            code: "task.failed",
            detail: e.to_string(),
        })?
}

pub(crate) struct DocEntry {
    pub rev: u32,
    pub name: String,
    pub path: PathBuf,
    pub password: Option<String>,
    pub watch: Arc<FileWatch>,
}

#[derive(Default)]
pub(crate) struct DocRegistry {
    pub docs: HashMap<DocId, DocEntry>,
    pub locked: HashMap<DocId, PathBuf>,
    pub deferred: HashMap<DocId, PathBuf>,
    pub edits: HashMap<DocId, Edits>,
    pub full_rewrite: HashSet<DocId>,
    pub owners: HashMap<DocId, String>,
    pub handed_off: HashSet<DocId>,
}

impl DocRegistry {
    pub(crate) fn discard(&mut self, id: DocId) -> Option<PathBuf> {
        self.edits.remove(&id);
        self.full_rewrite.remove(&id);
        self.locked.remove(&id);
        self.owners.remove(&id);
        self.handed_off.remove(&id);
        let from_docs = self.docs.remove(&id).map(|e| e.path);
        let from_deferred = self.deferred.remove(&id);
        from_docs.or(from_deferred)
    }
}

pub(crate) struct App {
    pub engine: Arc<PdfiumEngine>,
    pub registry: Mutex<DocRegistry>,
    pub next_id: AtomicU64,
    pub startup: Mutex<Vec<PathBuf>>,
    pub ready: AtomicBool,
    pub synctex_forward: Mutex<Option<synctex::ForwardRequest>>,
    pub settings: Mutex<Settings>,
    pub closed: Mutex<Vec<PathBuf>>,
    pub authorized: Mutex<HashSet<PathBuf>>,
    pub last_active: Mutex<String>,
    pub opening: Mutex<()>,
    pub store: JsonSettings,
    pub ocr_cancel: AtomicBool,
    pub components_cancel: AtomicBool,
}

impl App {
    pub(crate) fn new(
        engine: PdfiumEngine,
        store: JsonSettings,
        settings: Settings,
        startup: Vec<PathBuf>,
        synctex_forward: Option<synctex::ForwardRequest>,
    ) -> Self {
        Self {
            engine: Arc::new(engine),
            registry: Mutex::new(DocRegistry::default()),
            next_id: AtomicU64::new(1),
            startup: Mutex::new(startup),
            ready: AtomicBool::new(false),
            synctex_forward: Mutex::new(synctex_forward),
            settings: Mutex::new(settings),
            closed: Mutex::new(Vec::new()),
            authorized: Mutex::new(HashSet::new()),
            last_active: Mutex::new(MAIN.to_owned()),
            opening: Mutex::new(()),
            store,
            ocr_cancel: AtomicBool::new(false),
            components_cancel: AtomicBool::new(false),
        }
    }

    pub(crate) fn registry(&self) -> MutexGuard<'_, DocRegistry> {
        lock_or_recover(&self.registry)
    }

    pub(crate) fn settings(&self) -> MutexGuard<'_, Settings> {
        lock_or_recover(&self.settings)
    }

    pub(crate) fn new_doc_id(&self) -> DocId {
        DocId(self.next_id.fetch_add(1, Ordering::Relaxed))
    }

    pub(crate) fn has_doc(&self, id: DocId) -> bool {
        self.registry().docs.contains_key(&id)
    }

    pub(crate) fn doc_path(&self, id: DocId) -> Option<PathBuf> {
        self.registry().docs.get(&id).map(|e| e.path.clone())
    }

    pub(crate) fn doc_stem(&self, id: DocId) -> Option<String> {
        self.registry().docs.get(&id).map(|e| stem_of(&e.name))
    }

    pub(crate) fn doc_watch(&self, id: DocId) -> Option<Arc<FileWatch>> {
        self.registry().docs.get(&id).map(|e| e.watch.clone())
    }

    pub(crate) fn is_dirty(&self, id: DocId) -> bool {
        self.registry().edits.get(&id).is_some_and(Edits::dirty)
    }

    pub(crate) fn doc_by_path(&self, path: &Path) -> Option<DocId> {
        let reg = self.registry();
        doc_for_path(reg.docs.iter().map(|(id, e)| (*id, e.path.as_path())), path)
    }

    pub(crate) fn author(&self) -> String {
        self.settings().author.clone()
    }

    /// Mutates settings under lock, clones a snapshot, releases the lock, then saves to disk.
    pub(crate) fn update_settings<R>(
        &self,
        f: impl FnOnce(&mut Settings) -> R,
    ) -> Result<R, DomainError> {
        let (out, snapshot) = {
            let mut settings = self.settings();
            let out = f(&mut settings);
            (out, settings.clone())
        };
        self.store.save(&snapshot)?;
        Ok(out)
    }

    pub(crate) fn save_settings_best_effort<R>(&self, f: impl FnOnce(&mut Settings) -> R) -> R {
        let (out, snapshot) = {
            let mut settings = self.settings();
            let out = f(&mut settings);
            (out, settings.clone())
        };
        let _ = self.store.save(&snapshot);
        out
    }
}

pub(crate) fn stem_of(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_owned())
}

pub(crate) fn doc_for_path<'a>(
    open: impl IntoIterator<Item = (DocId, &'a Path)>,
    path: &Path,
) -> Option<DocId> {
    open.into_iter().find(|(_, p)| *p == path).map(|(id, _)| id)
}

#[derive(Serialize, Clone, Debug)]
pub(crate) struct IpcError {
    pub code: &'static str,
    pub detail: String,
}

impl From<DomainError> for IpcError {
    fn from(e: DomainError) -> Self {
        IpcError {
            code: e.code(),
            detail: format!("{e:?}"),
        }
    }
}

pub(crate) fn pdfium_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    if let Ok(dir) = std::env::var("ANNOWLTATE_PDFIUM_DIR") {
        return dir.into();
    }
    let bundled = app.path().resource_dir().map(|d| d.join("pdfium"));
    match bundled {
        Ok(d) if path_exists(&d) => d,
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/pdfium/current"),
    }
}

#[cfg(test)]
pub(crate) fn mock_app_with_state(dir: &Path) -> tauri::App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    let engine = PdfiumEngine::new(&pdfium_dir(app.handle())).unwrap();
    app.manage(App::new(
        engine,
        JsonSettings(dir.join("settings.json")),
        Settings::default(),
        Vec::new(),
        None,
    ));
    app
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-TAB-30
    #[test]
    fn open_file_is_found_by_path() {
        let (a, b) = (PathBuf::from("/a.pdf"), PathBuf::from("/b.pdf"));
        let open = [(DocId(1), a.as_path()), (DocId(2), b.as_path())];
        assert_eq!(doc_for_path(open, Path::new("/b.pdf")), Some(DocId(2)));
        assert_eq!(doc_for_path(open, Path::new("/c.pdf")), None);
    }

    #[test]
    fn stem_strips_pdf_extension_case_insensitively() {
        assert_eq!(stem_of("report.pdf"), "report");
        assert_eq!(stem_of("REPORT.PDF"), "REPORT");
        assert_eq!(stem_of("draft.v2.Pdf"), "draft.v2");
        assert_eq!(stem_of("noext"), "noext");
    }
}
