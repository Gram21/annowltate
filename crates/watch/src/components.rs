//! On-demand OCR components under one root: `engine/` (the Tesseract tree) and `tessdata/` (language files).
use crate::fs::{
    atomic_write, existing_file, file_names, io_err, path_exists, remove_file, traineddata_langs,
    unique_temp_name,
};
use annowltate_domain::components::{is_valid_id, ComponentKind, ComponentStore, ENGINE_ID};
use annowltate_domain::{DomainError, Result};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

#[cfg(not(test))]
const MAX_EXTRACTED: u64 = 256 << 20;
#[cfg(test)]
const MAX_EXTRACTED: u64 = 64 << 10;

#[cfg(windows)]
const EXE: &str = "tesseract.exe";
#[cfg(not(windows))]
const EXE: &str = "tesseract";

pub fn engine_exe(root: &Path) -> PathBuf {
    root.join("engine").join("bin").join(EXE)
}

pub fn tessdata_dir(root: &Path) -> PathBuf {
    root.join("tessdata")
}

pub struct FsComponents(pub PathBuf);

fn valid_id(id: &str) -> Result<()> {
    if is_valid_id(id) {
        Ok(())
    } else {
        Err(DomainError::ComponentUnavailable)
    }
}

impl ComponentStore for FsComponents {
    fn installed(&self) -> Vec<String> {
        let mut ids = Vec::new();
        if existing_file(&engine_exe(&self.0)).is_some() {
            ids.push(ENGINE_ID.to_string());
        }
        ids.extend(traineddata_langs(&tessdata_dir(&self.0)));
        ids
    }

    fn install(&self, kind: ComponentKind, id: &str, bytes: &[u8], sha256: &str) -> Result<()> {
        valid_id(id)?;
        if kind == ComponentKind::Engine && id != ENGINE_ID {
            return Err(DomainError::ComponentUnavailable);
        }
        if format!("{:x}", Sha256::digest(bytes)) != sha256 {
            return Err(DomainError::ComponentHashMismatch);
        }
        match kind {
            ComponentKind::Language => {
                let dir = tessdata_dir(&self.0);
                create_dir_all(&dir)?;
                atomic_write(&dir.join(format!("{id}.traineddata")), bytes).map_err(io_err)
            }
            ComponentKind::Engine => install_engine(&self.0, bytes),
        }
    }

    fn remove(&self, kind: ComponentKind, id: &str) -> Result<()> {
        valid_id(id)?;
        match kind {
            ComponentKind::Engine => remove_dir_all(&self.0.join("engine")),
            ComponentKind::Language => {
                let file = tessdata_dir(&self.0).join(format!("{id}.traineddata"));
                match remove_file(&file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_err(e)),
                    _ => Ok(()),
                }
            }
        }
    }
}

/// Unpacks into a staging folder next to `engine/`, then renames it into place. A failed check leaves no partial tree.
fn install_engine(root: &Path, bytes: &[u8]) -> Result<()> {
    create_dir_all(root)?;
    recover(root)?;
    let staging = root.join(unique_temp_name(".engine-", ".tmp"));
    let result = unpack(bytes, &staging).and_then(|()| {
        if existing_file(&staging.join("bin").join(EXE)).is_none() {
            return Err(DomainError::ComponentUnsafeArchive(
                "no bin/tesseract".into(),
            ));
        }
        swap_in(&staging, &root.join("engine"))
    });
    if result.is_err() {
        let _ = remove_dir_all(&staging);
    }
    result
}

/// Repairs a swap that a crash cut short: restores `engine.old` if `engine` is missing, else drops it.
/// Also removes stale `.engine-*.tmp` staging folders.
pub fn recover(root: &Path) -> Result<()> {
    let target = root.join("engine");
    let aside = root.join("engine.old");
    if path_exists(&aside) {
        if path_exists(&target) {
            remove_dir_all(&aside)?;
        } else {
            rename(&aside, &target)?;
        }
    }
    for name in file_names(root) {
        if name.starts_with(".engine-") && name.ends_with(".tmp") {
            let _ = remove_dir_all(&root.join(name));
        }
    }
    Ok(())
}

/// Moves the old tree aside, renames the new one in, then drops the old one. On failure the old tree comes back.
fn swap_in(new: &Path, target: &Path) -> Result<()> {
    let mut aside = target.as_os_str().to_owned();
    aside.push(".old");
    let aside = PathBuf::from(aside);
    remove_dir_all(&aside)?;
    let had_old = path_exists(target);
    if had_old {
        rename(target, &aside)?;
    }
    if let Err(e) = rename(new, target) {
        if had_old {
            let _ = rename(&aside, target);
        }
        return Err(e);
    }
    let _ = remove_dir_all(&aside);
    Ok(())
}

struct Capped<R> {
    inner: R,
    left: u64,
    exceeded: bool,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        if n as u64 > self.left {
            self.exceeded = true;
            return Err(std::io::Error::other("extracted size limit"));
        }
        self.left -= n as u64;
        Ok(n)
    }
}

fn unpack(bytes: &[u8], dest: &Path) -> Result<()> {
    create_dir_all(dest)?;
    let mut stream = Capped {
        inner: GzDecoder::new(bytes),
        left: MAX_EXTRACTED,
        exceeded: false,
    };
    let outcome = extract(&mut stream, dest);
    if stream.exceeded {
        return Err(DomainError::ComponentTooLarge);
    }
    outcome
}

fn extract(stream: &mut Capped<GzDecoder<&[u8]>>, dest: &Path) -> Result<()> {
    let unsafe_archive = |why: &str| DomainError::ComponentUnsafeArchive(why.into());
    let mut archive = tar::Archive::new(stream);
    archive.set_preserve_permissions(cfg!(unix));
    let entries = archive
        .entries()
        .map_err(|_| unsafe_archive("unreadable"))?;
    for entry in entries {
        let mut entry = entry.map_err(|_| unsafe_archive("unreadable"))?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            return Err(unsafe_archive("link or special entry"));
        }
        let path = entry
            .path()
            .map_err(|_| unsafe_archive("path"))?
            .into_owned();
        if !path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        {
            return Err(unsafe_archive("path"));
        }
        if !entry
            .unpack_in(dest)
            .map_err(|_| unsafe_archive("unreadable"))?
        {
            return Err(unsafe_archive("path"));
        }
    }
    Ok(())
}

#[allow(clippy::disallowed_methods)]
fn create_dir_all(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).map_err(io_err)
}

#[allow(clippy::disallowed_methods)]
fn remove_dir_all(path: &Path) -> Result<()> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_err(e)),
        _ => Ok(()),
    }
}

#[allow(clippy::disallowed_methods)]
fn rename(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to).map_err(io_err)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    fn gz_tar(entries: &[(&str, tar::EntryType, &[u8], &str)]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, kind, data, link) in entries {
            let mut h = tar::Header::new_ustar();
            h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            h.set_entry_type(*kind);
            h.set_mode(0o755);
            h.set_size(data.len() as u64);
            if *kind == tar::EntryType::Symlink {
                h.as_old_mut().linkname[..link.len()].copy_from_slice(link.as_bytes());
            }
            h.set_cksum();
            builder.append(&h, *data).unwrap();
        }
        let tar = builder.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, &tar).unwrap();
        gz.finish().unwrap()
    }

    #[cfg(windows)]
    const BIN: &str = "bin/tesseract.exe";
    #[cfg(not(windows))]
    const BIN: &str = "bin/tesseract";

    fn engine_archive() -> Vec<u8> {
        gz_tar(&[
            ("bin/", tar::EntryType::Directory, b"", ""),
            (BIN, tar::EntryType::Regular, b"#!exe", ""),
            ("lib/", tar::EntryType::Directory, b"", ""),
        ])
    }

    fn sha(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn fixture() -> (tempfile::TempDir, FsComponents) {
        let dir = tempfile::tempdir().unwrap();
        let store = FsComponents(dir.path().join("ocr"));
        (dir, store)
    }

    /// REQ-OCR-120
    #[test]
    fn language_is_written_only_when_its_hash_matches() {
        let (_dir, store) = fixture();
        let data = b"lang data";
        let wrong = store.install(ComponentKind::Language, "deu", data, &"0".repeat(64));
        assert_eq!(wrong, Err(DomainError::ComponentHashMismatch));
        assert!(store.installed().is_empty());
        store
            .install(ComponentKind::Language, "deu", data, &sha(data))
            .unwrap();
        assert_eq!(store.installed(), vec!["deu".to_string()]);
    }

    /// REQ-OCR-120
    #[test]
    fn engine_archive_is_unpacked_and_checked_before_it_is_visible() {
        let (_dir, store) = fixture();
        let archive = engine_archive();
        let bad = store.install(ComponentKind::Engine, ENGINE_ID, &archive, &"f".repeat(64));
        assert_eq!(bad, Err(DomainError::ComponentHashMismatch));
        assert!(store.installed().is_empty());
        store
            .install(ComponentKind::Engine, ENGINE_ID, &archive, &sha(&archive))
            .unwrap();
        assert_eq!(store.installed(), vec![ENGINE_ID.to_string()]);
        assert!(engine_exe(&store.0).is_file());
    }

    /// REQ-OCR-120
    #[test]
    fn archive_with_a_parent_path_is_refused_and_leaves_nothing() {
        let (_dir, store) = fixture();
        let archive = gz_tar(&[
            (BIN, tar::EntryType::Regular, b"x", ""),
            ("../escape.txt", tar::EntryType::Regular, b"x", ""),
        ]);
        let err = store.install(ComponentKind::Engine, ENGINE_ID, &archive, &sha(&archive));
        assert!(
            matches!(err, Err(DomainError::ComponentUnsafeArchive(_))),
            "{err:?}"
        );
        assert!(!store.0.join("escape.txt").exists());
        assert!(!store.0.parent().unwrap().join("escape.txt").exists());
        assert!(store.installed().is_empty());
        assert_eq!(std::fs::read_dir(&store.0).unwrap().count(), 0);
    }

    /// REQ-OCR-120
    #[test]
    fn archive_with_a_symlink_is_refused() {
        let (_dir, store) = fixture();
        let archive = gz_tar(&[
            (BIN, tar::EntryType::Regular, b"x", ""),
            ("bin/link", tar::EntryType::Symlink, b"", "/etc/passwd"),
        ]);
        let err = store.install(ComponentKind::Engine, ENGINE_ID, &archive, &sha(&archive));
        assert!(
            matches!(err, Err(DomainError::ComponentUnsafeArchive(_))),
            "{err:?}"
        );
        assert!(store.installed().is_empty());
    }

    /// REQ-OCR-120
    #[test]
    fn archive_without_the_engine_binary_is_refused() {
        let (_dir, store) = fixture();
        let archive = gz_tar(&[("lib/x.so", tar::EntryType::Regular, b"x", "")]);
        let err = store.install(ComponentKind::Engine, ENGINE_ID, &archive, &sha(&archive));
        assert!(
            matches!(err, Err(DomainError::ComponentUnsafeArchive(_))),
            "{err:?}"
        );
    }

    /// REQ-OCR-120
    #[test]
    fn archive_that_expands_past_the_limit_is_refused() {
        let (_dir, store) = fixture();
        let big = vec![0u8; MAX_EXTRACTED as usize + 1];
        let archive = gz_tar(&[(BIN, tar::EntryType::Regular, &big, "")]);
        let err = store.install(ComponentKind::Engine, ENGINE_ID, &archive, &sha(&archive));
        assert_eq!(err, Err(DomainError::ComponentTooLarge));
        assert!(store.installed().is_empty());
    }

    /// REQ-OCR-130
    #[test]
    fn failed_swap_keeps_the_old_engine_and_a_good_swap_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("engine");
        let old = target.join("bin");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("old"), b"1").unwrap();
        assert!(swap_in(&dir.path().join("missing"), &target).is_err());
        assert!(old.join("old").exists());
        assert!(!dir.path().join("engine.old").exists());

        let new = dir.path().join("new");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("new"), b"2").unwrap();
        swap_in(&new, &target).unwrap();
        assert!(target.join("new").exists() && !old.join("old").exists());
        assert!(!dir.path().join("engine.old").exists());
    }

    #[test]
    fn recover_restores_a_missing_engine_and_drops_a_stale_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        recover(root).unwrap();

        std::fs::create_dir_all(root.join("engine.old")).unwrap();
        std::fs::write(root.join("engine.old").join("f"), b"1").unwrap();
        std::fs::create_dir_all(root.join(".engine-123-0.tmp")).unwrap();
        recover(root).unwrap();
        assert!(root.join("engine").join("f").exists());
        assert!(!root.join("engine.old").exists());
        assert!(!root.join(".engine-123-0.tmp").exists());

        std::fs::create_dir_all(root.join("engine.old")).unwrap();
        recover(root).unwrap();
        assert!(root.join("engine").join("f").exists());
        assert!(!root.join("engine.old").exists());
    }

    #[test]
    fn remove_deletes_the_engine_and_one_language_and_ignores_missing_files() {
        let (_dir, store) = fixture();
        let archive = engine_archive();
        store
            .install(ComponentKind::Engine, ENGINE_ID, &archive, &sha(&archive))
            .unwrap();
        store
            .install(ComponentKind::Language, "eng", b"e", &sha(b"e"))
            .unwrap();
        store.remove(ComponentKind::Language, "eng").unwrap();
        store.remove(ComponentKind::Language, "eng").unwrap();
        assert_eq!(store.installed(), vec![ENGINE_ID.to_string()]);
        store.remove(ComponentKind::Engine, ENGINE_ID).unwrap();
        assert!(store.installed().is_empty());
    }

    /// REQ-OCR-120
    #[test]
    fn ids_that_are_not_plain_names_are_refused() {
        let (_dir, store) = fixture();
        assert_eq!(
            store.install(ComponentKind::Language, "../x", b"", &sha(b"")),
            Err(DomainError::ComponentUnavailable)
        );
        assert_eq!(
            store.install(ComponentKind::Engine, "other", b"", &sha(b"")),
            Err(DomainError::ComponentUnavailable)
        );
        assert_eq!(
            store.remove(ComponentKind::Language, "a/b"),
            Err(DomainError::ComponentUnavailable)
        );
    }
}
