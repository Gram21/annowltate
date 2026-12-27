use annowltate_domain::{DomainError, Result, SourceFiles};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn io_err(e: impl std::fmt::Display) -> DomainError {
    DomainError::FileUnreadable(e.to_string())
}

pub(crate) fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

pub(crate) fn unique_temp_name(prefix: &str, suffix: &str) -> String {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{}-{seq}{suffix}", std::process::id())
}

pub struct FsSource;

impl SourceFiles for FsSource {
    #[allow(clippy::disallowed_methods)]
    fn read_all(&self, path: &Path) -> Result<Vec<u8>> {
        std::fs::read(path).map_err(io_err)
    }
}

/// The SyncTeX file next to `pdf`: `<name>.synctex.gz` or `<name>.synctex`, whichever is newer (REQ-SYN-90).
#[allow(clippy::disallowed_methods)]
pub fn synctex_file(pdf: &Path) -> Option<PathBuf> {
    ["synctex.gz", "synctex"]
        .into_iter()
        .map(|ext| pdf.with_extension(ext))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, p)| p)
}

#[allow(clippy::disallowed_methods)]
pub fn path_exists(path: &Path) -> bool {
    path.exists()
}

/// Canonical path of an existing regular file, or `None`.
#[allow(clippy::disallowed_methods)]
pub fn existing_file(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok().filter(|p| p.is_file())
}

#[allow(clippy::disallowed_methods)]
pub fn remove_file(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)
}

/// Names of the entries in `dir`. Empty when `dir` cannot be read.
#[allow(clippy::disallowed_methods)]
pub fn file_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

/// Strip the `.traineddata` suffix from a filename, if present.
pub fn strip_traineddata(name: &str) -> Option<&str> {
    name.strip_suffix(".traineddata")
}

/// Language ids from `.traineddata` files in `dir`.
pub fn traineddata_langs(dir: &Path) -> Vec<String> {
    file_names(dir)
        .into_iter()
        .filter_map(|n| strip_traineddata(&n).map(str::to_owned))
        .collect()
}

const LOCK_RETRY: Duration = if cfg!(windows) {
    Duration::from_secs(2)
} else {
    Duration::ZERO
};

fn is_transient_lock_err(err: &std::io::Error) -> bool {
    let transient_win = cfg!(windows) && matches!(err.raw_os_error(), Some(32 | 33));
    err.kind() == std::io::ErrorKind::PermissionDenied || transient_win
}

pub(crate) fn retry_for<T>(
    budget: Duration,
    step: Duration,
    mut op: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let start = std::time::Instant::now();
    loop {
        match op() {
            Err(e) if is_transient_lock_err(&e) && start.elapsed() < budget => {
                std::thread::sleep(step);
            }
            done => return done,
        }
    }
}

#[allow(clippy::disallowed_methods)]
fn atomic_write_to_tmp(
    path: &Path,
    tmp: &Path,
    bytes: &[u8],
    mode: Option<u32>,
) -> std::io::Result<()> {
    let mut opts = std::fs::File::options();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(m) = mode {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(m);
    }
    #[cfg(not(unix))]
    let _ = mode;
    // Do not remove `tmp` if `create_new` itself fails (e.g. a planted symlink).
    let mut f = opts.open(tmp)?;
    (|| {
        #[cfg(unix)]
        if let Some(m) = mode {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(m))?;
        } else if let Ok(meta) = std::fs::metadata(path) {
            let _ = f.set_permissions(meta.permissions());
        }
        #[cfg(not(unix))]
        if let Ok(meta) = std::fs::metadata(path) {
            let _ = f.set_permissions(meta.permissions());
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        retry_for(LOCK_RETRY, Duration::from_millis(50), || {
            std::fs::rename(tmp, path)
        })
    })()
    .inspect_err(|_| {
        let _ = std::fs::remove_file(tmp);
    })?;
    #[cfg(unix)]
    std::fs::File::open(parent_dir(path))?.sync_all()?;
    Ok(())
}

/// Write via a uniquely named temp file in the same folder with an optional Unix mode, fsync, then rename.
pub(crate) fn atomic_write_mode(
    path: &Path,
    bytes: &[u8],
    mode: Option<u32>,
) -> std::io::Result<()> {
    let dir = parent_dir(path);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("out");
    let tmp = dir.join(unique_temp_name(&format!(".{name}.owl-"), ".tmp"));
    atomic_write_to_tmp(path, &tmp, bytes, mode)
}

/// REQ-PLT-90
/// Write via temp file in the same folder, fsync, then rename over the target.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_write_mode(path, bytes, None)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    fn pdf(tag: &str) -> Vec<u8> {
        format!("%PDF-1.4\n{tag}\n%%EOF\n").into_bytes()
    }

    #[test]
    fn parent_dir_uses_dot_for_bare_relative_paths() {
        assert_eq!(parent_dir(Path::new("settings.json")), Path::new("."));
        assert_eq!(parent_dir(Path::new("sub/settings.json")), Path::new("sub"));
        assert_eq!(parent_dir(Path::new("/a/b.pdf")), Path::new("/a"));
    }

    /// REQ-SYN-90
    #[test]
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

        let mut permanent_calls = 0;
        let err = retry_for::<()>(Duration::from_secs(2), Duration::from_millis(10), || {
            permanent_calls += 1;
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        });
        assert_eq!(err.unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert_eq!(permanent_calls, 1);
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

    /// REQ-PLT-90: a symlink planted at the temp path is not followed, and subsequent writes still succeed.
    #[cfg(unix)]
    #[test]
    fn atomic_write_does_not_follow_a_planted_temp_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pdf");
        let victim = dir.path().join("victim");
        std::fs::write(&victim, b"keep").unwrap();
        let tmp = dir.path().join(".a.pdf.owl-planted.tmp");
        std::os::unix::fs::symlink(&victim, &tmp).unwrap();
        assert!(atomic_write_to_tmp(&path, &tmp, &pdf("new"), None).is_err());
        assert_eq!(std::fs::read(&victim).unwrap(), b"keep");
        assert!(tmp.symlink_metadata().is_ok());
        atomic_write(&path, &pdf("new")).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), pdf("new"));
    }
}
