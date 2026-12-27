use crate::fs::{parent_dir, FsSource};
use annowltate_domain::SourceFiles;
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub fn looks_like_pdf(bytes: &[u8]) -> bool {
    let tail = &bytes[bytes.len().saturating_sub(1024)..];
    bytes.starts_with(b"%PDF-") && tail.windows(5).any(|w| w == b"%%EOF")
}

const POLL_EVERY: Duration = Duration::from_secs(1);

/// Watches one file. Calls `on_change` with new bytes when content differs from the last seen hash.
/// If the operating system cannot watch the folder, the file is checked every second (REQ-LIV-130).
pub struct FileWatch {
    _debouncer: Option<Debouncer<RecommendedWatcher, RecommendedCache>>,
    last: Arc<Mutex<blake3::Hash>>,
    live: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    check: Arc<dyn Fn() + Send + Sync>,
}

impl FileWatch {
    pub fn start(
        path: PathBuf,
        initial: &[u8],
        settle: Duration,
        on_change: impl Fn(Vec<u8>) + Send + Sync + 'static,
    ) -> notify::Result<Self> {
        Self::start_with(path, initial, settle, on_change, false)
    }

    /// REQ-LIV-30, REQ-LIV-80
    fn start_with(
        path: PathBuf,
        initial: &[u8],
        settle: Duration,
        on_change: impl Fn(Vec<u8>) + Send + Sync + 'static,
        force_poll: bool,
    ) -> notify::Result<Self> {
        let last = Arc::new(Mutex::new(blake3::hash(initial)));
        let live = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let dir = parent_dir(&path).to_path_buf();
        let is_active = |live: &AtomicBool, stop: &AtomicBool| {
            live.load(Ordering::SeqCst) && !stop.load(Ordering::SeqCst)
        };
        let check: Arc<dyn Fn() + Send + Sync> = {
            let (p, l, live, stop) = (path.clone(), last.clone(), live.clone(), stop.clone());
            Arc::new(move || {
                // ponytail: bounded retry covers writers that finish late
                for _ in 0..10 {
                    if !is_active(&live, &stop) {
                        return;
                    }
                    if let Ok(bytes) = FsSource.read_all(&p) {
                        if looks_like_pdf(&bytes) {
                            let h = blake3::hash(&bytes);
                            let mut last = l.lock().unwrap();
                            if !is_active(&live, &stop) {
                                return;
                            }
                            if *last != h {
                                *last = h;
                                drop(last);
                                if is_active(&live, &stop) {
                                    on_change(bytes);
                                }
                            }
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            })
        };
        let native = if force_poll {
            None
        } else {
            let (c, name) = (check.clone(), path.file_name().map(|n| n.to_owned()));
            new_debouncer(settle, None, move |res: DebounceEventResult| {
                let Ok(events) = res else { return };
                if events
                    .iter()
                    .any(|e| e.paths.iter().any(|x| x.file_name() == name.as_deref()))
                {
                    c();
                }
            })
            .and_then(|mut d| d.watch(&dir, RecursiveMode::NonRecursive).map(|()| d))
            .ok()
        };
        if native.is_none() {
            let (c, stop) = (check.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(POLL_EVERY);
                    c();
                }
            });
        }
        Ok(Self {
            _debouncer: native,
            last,
            live,
            stop,
            check,
        })
    }

    /// Turn reloading for this file off or on. Turning it on picks up a change made meanwhile (REQ-LIV-110).
    pub fn set_live(&self, on: bool) {
        self.live.store(on, Ordering::SeqCst);
        if on {
            let check = self.check.clone();
            std::thread::spawn(move || check());
        }
    }

    /// Record bytes the app wrote itself so the watcher ignores them (REQ-LIV-120).
    pub fn mark_own_write(&self, bytes: &[u8]) {
        *self.last.lock().unwrap() = blake3::hash(bytes);
    }
}

impl Drop for FileWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use crate::fs::atomic_write;
    use std::io::Write;
    use std::path::Path;
    use std::sync::mpsc::channel;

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

    /// REQ-LIV-20: an external writer that truncates the open file and writes later succeeds and reloads.
    #[test]
    fn external_truncate_then_write_succeeds_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (_w, rx) = watch(&path, 100);
        let mut file = std::fs::File::options()
            .write(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        file.write_all(&pdf("v2")).unwrap();
        file.sync_all().unwrap();
        drop(file);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), pdf("v2"));
    }

    /// REQ-LIV-20: an external process deletes the source file and creates it again; the reload fires.
    #[test]
    fn external_delete_then_recreate_succeeds_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (_w, rx) = watch(&path, 100);
        std::fs::remove_file(&path).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(&path, pdf("v2")).unwrap();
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

    /// REQ-LIV-130: with the native watcher off, the file is polled and a change arrives.
    #[test]
    fn polling_fallback_delivers_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (tx, rx) = channel();
        let _w = FileWatch::start_with(
            path.clone(),
            &pdf("v1"),
            Duration::from_millis(100),
            move |b| tx.send(b).unwrap(),
            true,
        )
        .unwrap();
        std::fs::write(&path, pdf("v2")).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), pdf("v2"));
    }

    /// REQ-LIV-110: no reload while off; turning it on delivers the pending change.
    #[test]
    fn live_reload_off_holds_changes_until_turned_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        atomic_write(&path, &pdf("v1")).unwrap();
        let (w, rx) = watch(&path, 100);
        w.set_live(false);
        std::fs::write(&path, pdf("v2")).unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(800)).is_err());
        w.set_live(true);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), pdf("v2"));
    }

    /// REQ-TAB-200: the watcher of a background document reloads it while another document is active.
    #[test]
    fn background_document_reloads_while_another_document_is_active() {
        let dir = tempfile::tempdir().unwrap();
        let (active, background) = (dir.path().join("a.pdf"), dir.path().join("b.pdf"));
        atomic_write(&active, &pdf("a1")).unwrap();
        atomic_write(&background, &pdf("b1")).unwrap();
        let (tx_a, rx_a) = channel();
        let _active = FileWatch::start(
            active.clone(),
            &pdf("a1"),
            Duration::from_millis(100),
            move |b| tx_a.send(b).unwrap(),
        )
        .unwrap();
        let (tx_b, rx_b) = channel();
        let _background = FileWatch::start(
            background.clone(),
            &pdf("b1"),
            Duration::from_millis(100),
            move |b| tx_b.send(b).unwrap(),
        )
        .unwrap();

        std::fs::write(&background, pdf("b2")).unwrap();
        assert_eq!(
            rx_b.recv_timeout(Duration::from_secs(5)).unwrap(),
            pdf("b2")
        );
        assert!(rx_a.recv_timeout(Duration::from_millis(800)).is_err());
    }

    #[test]
    fn rejects_truncated_pdf() {
        assert!(!looks_like_pdf(b"%PDF-1.4\npartial"));
        assert!(looks_like_pdf(&pdf("x")));
    }
}
