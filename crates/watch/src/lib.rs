//! File access and change detection. The only crate that touches `std::fs`.
//! No handle stays open: files are read fully, then closed (REQ-LIV-10).
use annowltate_domain::{DomainError, Result, Settings, SettingsStore, SourceFiles};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod ghostscript;
pub use ghostscript::{ghostscript, ghostscript_pdfa};

pub struct FsSource;

impl SourceFiles for FsSource {
    #[allow(clippy::disallowed_methods)]
    fn read_all(&self, path: &Path) -> Result<Vec<u8>> {
        std::fs::read(path).map_err(|e| DomainError::FileUnreadable(e.to_string()))
    }
}

/// The SyncTeX file next to `pdf`: `<name>.synctex.gz` or `<name>.synctex`, whichever is newer (REQ-SYN-90).
pub fn synctex_file(pdf: &Path) -> Option<PathBuf> {
    ["synctex.gz", "synctex"]
        .into_iter()
        .map(|ext| pdf.with_extension(ext))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, p)| p)
}

/// Canonical path of an existing regular file, or `None`.
pub fn existing_file(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok().filter(|p| p.is_file())
}

pub struct JsonSettings(pub PathBuf);

impl SettingsStore for JsonSettings {
    #[allow(clippy::disallowed_methods)]
    fn load(&self) -> Settings {
        std::fs::read(&self.0)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    #[allow(clippy::disallowed_methods)]
    fn save(&self, settings: &Settings) -> Result<()> {
        if let Some(dir) = self.0.parent() {
            std::fs::create_dir_all(dir).map_err(|e| DomainError::FileUnreadable(e.to_string()))?;
        }
        let bytes = serde_json::to_vec_pretty(settings)
            .map_err(|e| DomainError::FileUnreadable(e.to_string()))?;
        #[cfg(unix)]
        owner_only(&self.0).map_err(|e| DomainError::FileUnreadable(e.to_string()))?;
        atomic_write(&self.0, &bytes).map_err(|e| DomainError::FileUnreadable(e.to_string()))
    }
}

const LOCK_RETRY: Duration = if cfg!(windows) {
    Duration::from_secs(2)
} else {
    Duration::ZERO
};

fn retry_for<T>(
    budget: Duration,
    step: Duration,
    mut op: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let start = std::time::Instant::now();
    loop {
        match op() {
            Err(_) if start.elapsed() < budget => std::thread::sleep(step),
            done => return done,
        }
    }
}

#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn owner_only(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// Write via temp file in the same folder, fsync, then rename over the target.
#[allow(clippy::disallowed_methods)]
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("out");
    let tmp = dir.join(format!(".{name}.owl-{}.tmp", std::process::id()));
    let mut f = std::fs::File::create(&tmp)?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = f.set_permissions(meta.permissions());
    }
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    retry_for(LOCK_RETRY, Duration::from_millis(50), || {
        std::fs::rename(&tmp, path)
    })
    .inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all()?;
    Ok(())
}

pub fn looks_like_pdf(bytes: &[u8]) -> bool {
    let tail = &bytes[bytes.len().saturating_sub(1024)..];
    bytes.starts_with(b"%PDF-") && tail.windows(5).any(|w| w == b"%%EOF")
}

/// Watches one file. Calls `on_change` with new bytes when content differs from the last seen hash.
pub struct FileWatch {
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
    last: Arc<Mutex<blake3::Hash>>,
}

impl FileWatch {
    pub fn start(
        path: PathBuf,
        initial: &[u8],
        settle: Duration,
        on_change: impl Fn(Vec<u8>) + Send + 'static,
    ) -> notify::Result<Self> {
        let last = Arc::new(Mutex::new(blake3::hash(initial)));
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let (p, l) = (path, last.clone());
        let mut debouncer = new_debouncer(settle, None, move |res: DebounceEventResult| {
            let Ok(events) = res else { return };
            if !events
                .iter()
                .any(|e| e.paths.iter().any(|x| x.file_name() == p.file_name()))
            {
                return;
            }
            // ponytail: bounded retry covers writers that finish late; no poll fallback yet (REQ-LIV-130)
            for _ in 0..10 {
                if let Ok(bytes) = FsSource.read_all(&p) {
                    if looks_like_pdf(&bytes) {
                        let h = blake3::hash(&bytes);
                        let mut last = l.lock().unwrap();
                        if *last != h {
                            *last = h;
                            drop(last);
                            on_change(bytes);
                        }
                        return;
                    }
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        })?;
        debouncer.watch(&dir, RecursiveMode::NonRecursive)?;
        Ok(Self {
            _debouncer: debouncer,
            last,
        })
    }

    /// Record bytes the app wrote itself so the watcher ignores them (REQ-LIV-120).
    pub fn mark_own_write(&self, bytes: &[u8]) {
        *self.last.lock().unwrap() = blake3::hash(bytes);
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// REQ-SYN-90
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn synctex_file_prefers_the_newer_of_gz_and_plain() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("main.pdf");
        assert_eq!(synctex_file(&pdf), None);
        std::fs::write(dir.path().join("main.synctex.gz"), b"gz").unwrap();
        std::fs::write(dir.path().join("main.synctex"), b"plain").unwrap();
        let plain = dir.path().join("main.synctex");
        std::fs::File::options()
            .write(true)
            .open(&plain)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + Duration::from_secs(60))
            .unwrap();
        assert_eq!(synctex_file(&pdf), Some(plain));
    }

    /// REQ-PLT-100: a blocked target is retried for the budget, then the error is returned.
    #[test]
    fn retry_for_retries_until_success_or_budget() {
        let mut calls = 0;
        let ok = retry_for(Duration::from_secs(2), Duration::from_millis(1), || {
            calls += 1;
            if calls < 3 {
                Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
            } else {
                Ok(calls)
            }
        });
        assert_eq!(ok.unwrap(), 3);

        let start = std::time::Instant::now();
        let err = retry_for::<()>(
            Duration::from_millis(100),
            Duration::from_millis(10),
            || Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
        );
        assert!(err.is_err());
        assert!(start.elapsed() >= Duration::from_millis(100));
    }

    /// REQ-PLT-90: a successful write replaces the content and leaves no temp file.
    #[test]
    fn atomic_write_replaces_content_without_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("old")).unwrap();
        atomic_write(&path, &pdf("new")).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), pdf("new"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// REQ-PLT-90: if the final rename fails, the target is untouched and the temp file is removed.
    #[test]
    fn atomic_write_failure_keeps_target_and_removes_temp() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("target");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("keep"), b"old").unwrap();
        assert!(atomic_write(&path, &pdf("new")).is_err());
        assert_eq!(std::fs::read(path.join("keep")).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    fn pdf(tag: &str) -> Vec<u8> {
        format!("%PDF-1.4\n{tag}\n%%EOF\n").into_bytes()
    }

    /// REQ-LIV-120
    #[test]
    fn detects_in_place_and_rename_writes_and_ignores_own_and_identical() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (tx, rx) = channel();
        let w = FileWatch::start(
            path.clone(),
            &pdf("v1"),
            Duration::from_millis(100),
            move |b| tx.send(b).unwrap(),
        )
        .unwrap();

        std::fs::write(&path, pdf("v2")).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), pdf("v2"));

        atomic_write(&path, &pdf("v3")).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), pdf("v3"));

        std::fs::write(&path, pdf("v3")).unwrap();
        assert!(
            rx.recv_timeout(Duration::from_millis(800)).is_err(),
            "identical content must not reload"
        );

        w.mark_own_write(&pdf("v4"));
        atomic_write(&path, &pdf("v4")).unwrap();
        assert!(
            rx.recv_timeout(Duration::from_millis(800)).is_err(),
            "own write must not reload"
        );
    }

    fn watch(path: &Path, settle_ms: u64) -> (FileWatch, std::sync::mpsc::Receiver<Vec<u8>>) {
        let (tx, rx) = channel();
        let w = FileWatch::start(
            path.to_path_buf(),
            &pdf("v1"),
            Duration::from_millis(settle_ms),
            move |b| tx.send(b).unwrap(),
        )
        .unwrap();
        (w, rx)
    }

    /// REQ-LIV-30: a changed file is delivered within 1 s of the write.
    #[test]
    fn reload_arrives_within_one_second_of_the_settle_interval() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (_w, rx) = watch(&path, 300);
        let start = std::time::Instant::now();
        std::fs::write(&path, pdf("v2")).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), pdf("v2"));
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    /// REQ-LIV-80: replacing the file by rename reloads like an in-place write.
    #[test]
    fn rename_over_the_source_file_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (_w, rx) = watch(&path, 100);
        let tmp = dir.path().join("build.tmp");
        std::fs::write(&tmp, pdf("v2")).unwrap();
        std::fs::rename(&tmp, &path).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), pdf("v2"));
    }

    /// REQ-LIV-90: a new timestamp with identical content does not reload.
    #[test]
    fn touching_the_file_without_a_content_change_does_not_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (_w, rx) = watch(&path, 100);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + Duration::from_secs(5))
            .unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(800)).is_err());
    }

    #[test]
    fn rejects_truncated_pdf() {
        assert!(!looks_like_pdf(b"%PDF-1.4\npartial"));
        assert!(looks_like_pdf(&pdf("x")));
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    use annowltate_domain::{Session, SessionGroup, SessionTab};

    /// REQ-VIW-340
    #[test]
    fn settings_round_trip_and_corrupt_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("sub/settings.json"));
        assert_eq!(store.load(), Settings::default());
        let mut s = Settings::default();
        s.touch("/a.pdf");
        s.set_view("/a.pdf", 3, 2.0);
        store.save(&s).unwrap();
        assert_eq!(store.load(), s);
        atomic_write(&store.0, b"{not json").unwrap();
        assert_eq!(store.load(), Settings::default());
    }

    /// REQ-SIG-60, REQ-SIG-70
    #[test]
    fn signature_library_persists_and_deletion_removes_the_data() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        let mut s = Settings {
            signatures: vec!["SIGDATA1".into(), "SIGDATA2".into()],
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().signatures, s.signatures);
        s.signatures.remove(0);
        store.save(&s).unwrap();
        let raw = String::from_utf8(FsSource.read_all(&store.0).unwrap()).unwrap();
        assert!(!raw.contains("SIGDATA1") && raw.contains("SIGDATA2"));
    }

    /// REQ-SIG-80
    #[cfg(unix)]
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn settings_file_is_readable_by_the_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("sub/settings.json"));
        store.save(&Settings::default()).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&store.0), 0o600);
        std::fs::set_permissions(&store.0, std::fs::Permissions::from_mode(0o644)).unwrap();
        store.save(&Settings::default()).unwrap();
        assert_eq!(mode(&store.0), 0o600);
    }

    /// REQ-TAB-160
    #[test]
    fn restore_setting_defaults_on_and_persists_off() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        atomic_write(&store.0, br#"{"recent":[]}"#).unwrap();
        assert!(store.load().restore_session);
        let s = Settings {
            restore_session: false,
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert!(!store.load().restore_session);
    }

    /// REQ-PLT-140
    #[test]
    fn window_geometry_persists_and_defaults_to_none() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        atomic_write(&store.0, br#"{"recent":[]}"#).unwrap();
        assert_eq!(store.load().window, None);
        let s = Settings {
            window: Some([10, 20, 900, 700]),
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().window, Some([10, 20, 900, 700]));
    }

    /// REQ-TAB-160
    #[test]
    fn session_round_trips_with_groups_and_active_tab() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        let s = Settings {
            session: Session {
                tabs: vec![SessionTab {
                    path: "/a.pdf".into(),
                    group: Some("g".into()),
                    pinned: true,
                    page: 4,
                    zoom: 1.5,
                }],
                groups: vec![SessionGroup {
                    id: "g".into(),
                    name: "Papers".into(),
                    color: "#3d7a9c".into(),
                    collapsed: false,
                }],
                active: Some(0),
            },
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().session, s.session);
    }
}
