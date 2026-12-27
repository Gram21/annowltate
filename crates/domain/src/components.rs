use crate::{DomainError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ENGINE_ID: &str = "tesseract";

pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
const HOSTS: [&str; 4] = [
    "github.com",
    "objects.githubusercontent.com",
    "raw.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    Engine,
    Language,
}

/// One downloadable file. `sha256` is `None` when the build has no artifact for this component.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Component {
    pub id: String,
    pub version: String,
    pub licence: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

/// `engine` maps a platform key such as `macos-aarch64` to the engine archive for that platform.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Manifest {
    pub engine: BTreeMap<String, Component>,
    pub languages: Vec<Component>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentState {
    pub id: String,
    pub version: String,
    pub licence: String,
    pub size: u64,
    pub available: bool,
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OcrStatus {
    pub engine: Option<ComponentState>,
    pub languages: Vec<ComponentState>,
}

/// Port: installed OCR components under one root folder. Implemented in `annowltate-watch`.
pub trait ComponentStore: Send + Sync {
    /// Ids of installed components: the engine id and each language id.
    fn installed(&self) -> Vec<String>;
    /// Checks `sha256` (lowercase hex) of `bytes` before any write. Nothing is written when the check fails.
    fn install(&self, kind: ComponentKind, id: &str, bytes: &[u8], sha256: &str) -> Result<()>;
    fn remove(&self, kind: ComponentKind, id: &str) -> Result<()>;
}

/// Port: HTTPS download. Implemented by the app shell. Fails above `max_bytes` and when `cancelled` returns true.
pub trait Downloader: Send + Sync {
    fn fetch(
        &self,
        url: &str,
        max_bytes: u64,
        cancelled: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Vec<u8>>;
}

/// REQ-OCR-120
/// Only `https` URLs on the allow-listed hosts. The host must match exactly, so user info and ports fail.
pub fn check_url(url: &str) -> Result<()> {
    match url
        .strip_prefix("https://")
        .and_then(|r| r.split('/').next())
    {
        Some(host) if HOSTS.contains(&host) => Ok(()),
        _ => Err(DomainError::ComponentUrlNotAllowed),
    }
}

pub fn status(manifest: &Manifest, platform: &str, installed: &[String]) -> OcrStatus {
    let state = |c: &Component| ComponentState {
        id: c.id.clone(),
        version: c.version.clone(),
        licence: c.licence.clone(),
        size: c.size,
        available: c.sha256.is_some(),
        installed: installed.contains(&c.id),
    };
    OcrStatus {
        engine: manifest.engine.get(platform).map(state),
        languages: manifest.languages.iter().map(state).collect(),
    }
}

fn resolve<'a>(
    manifest: &'a Manifest,
    platform: &str,
    id: &str,
) -> Result<(ComponentKind, &'a Component)> {
    if id == ENGINE_ID {
        return manifest
            .engine
            .get(platform)
            .map(|c| (ComponentKind::Engine, c))
            .ok_or(DomainError::ComponentUnavailable);
    }
    manifest
        .languages
        .iter()
        .find(|c| c.id == id)
        .map(|c| (ComponentKind::Language, c))
        .ok_or(DomainError::ComponentUnavailable)
}

/// REQ-OCR-110, REQ-OCR-120
pub fn install(
    store: &dyn ComponentStore,
    downloader: &dyn Downloader,
    manifest: &Manifest,
    platform: &str,
    id: &str,
    cancelled: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let (kind, c) = resolve(manifest, platform, id)?;
    check_url(&c.url)?;
    let sha256 = c
        .sha256
        .as_deref()
        .ok_or(DomainError::ComponentUnavailable)?;
    let bytes = downloader.fetch(&c.url, c.size, cancelled, progress)?;
    store.install(kind, &c.id, &bytes, sha256)
}

pub fn remove(
    store: &dyn ComponentStore,
    manifest: &Manifest,
    platform: &str,
    id: &str,
) -> Result<()> {
    let (kind, c) = resolve(manifest, platform, id)?;
    store.remove(kind, &c.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn component(id: &str, url: &str, sha: Option<&str>) -> Component {
        Component {
            id: id.into(),
            version: "1".into(),
            licence: "Apache-2.0".into(),
            url: url.into(),
            size: 4,
            sha256: sha.map(String::from),
        }
    }

    fn manifest() -> Manifest {
        Manifest {
            engine: BTreeMap::from([
                (
                    "linux-x86_64".to_string(),
                    component(
                        ENGINE_ID,
                        "https://github.com/a/b/engine.tar.gz",
                        Some("aa"),
                    ),
                ),
                (
                    "macos-aarch64".to_string(),
                    component(ENGINE_ID, "https://github.com/a/b/mac.tar.gz", None),
                ),
            ]),
            languages: vec![
                component(
                    "eng",
                    "https://raw.githubusercontent.com/x/eng.traineddata",
                    Some("bb"),
                ),
                component("deu", "https://evil.example/deu.traineddata", Some("cc")),
            ],
        }
    }

    #[derive(Default)]
    struct FakeStore {
        installed: Mutex<Vec<(ComponentKind, String, String)>>,
        removed: Mutex<Vec<String>>,
    }

    impl ComponentStore for FakeStore {
        fn installed(&self) -> Vec<String> {
            self.installed
                .lock()
                .unwrap()
                .iter()
                .map(|i| i.1.clone())
                .collect()
        }
        fn install(&self, kind: ComponentKind, id: &str, bytes: &[u8], sha256: &str) -> Result<()> {
            self.installed.lock().unwrap().push((
                kind,
                id.into(),
                format!("{}:{sha256}", bytes.len()),
            ));
            Ok(())
        }
        fn remove(&self, _: ComponentKind, id: &str) -> Result<()> {
            self.removed.lock().unwrap().push(id.into());
            Ok(())
        }
    }

    struct FakeDownloader {
        calls: Mutex<Vec<(String, u64)>>,
        result: Result<Vec<u8>>,
    }

    impl Downloader for FakeDownloader {
        fn fetch(
            &self,
            url: &str,
            max_bytes: u64,
            _: &dyn Fn() -> bool,
            progress: &mut dyn FnMut(u64, u64),
        ) -> Result<Vec<u8>> {
            self.calls.lock().unwrap().push((url.into(), max_bytes));
            progress(1, max_bytes);
            match &self.result {
                Ok(b) => Ok(b.clone()),
                Err(e) => Err(DomainError::ComponentDownload(e.to_string())),
            }
        }
    }

    fn downloader(result: Result<Vec<u8>>) -> FakeDownloader {
        FakeDownloader {
            calls: Mutex::new(Vec::new()),
            result,
        }
    }

    /// REQ-OCR-120
    #[test]
    fn allows_only_https_on_listed_hosts() {
        assert!(
            check_url("https://github.com/Gram21/annowltate/releases/download/v1/x.tar.gz").is_ok()
        );
        assert!(check_url("https://objects.githubusercontent.com/x").is_ok());
        assert!(check_url("https://release-assets.githubusercontent.com/x").is_ok());
        assert!(check_url(
            "https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/c/eng.traineddata"
        )
        .is_ok());
        for bad in [
            "http://github.com/x",
            "https://github.com.evil.example/x",
            "https://evil@github.com/x",
            "https://github.com:8443/x",
            "https://github.com?x",
            "file:///etc/passwd",
            "https://",
            "",
        ] {
            assert_eq!(
                check_url(bad),
                Err(DomainError::ComponentUrlNotAllowed),
                "{bad}"
            );
        }
    }

    /// REQ-OCR-110
    #[test]
    fn status_reports_size_availability_and_installed_state() {
        let s = status(&manifest(), "macos-aarch64", &["eng".to_string()]);
        let engine = s.engine.unwrap();
        assert!(!engine.available);
        assert!(!engine.installed);
        assert!(s.languages[0].installed);
        assert!(s.languages[0].available);
        assert!(!s.languages[1].installed);
        assert!(status(&manifest(), "windows-x86_64", &[]).engine.is_none());
    }

    /// REQ-OCR-110
    #[test]
    fn install_downloads_then_hands_the_checked_hash_to_the_store() {
        let store = FakeStore::default();
        let dl = downloader(Ok(vec![1, 2, 3, 4]));
        install(
            &store,
            &dl,
            &manifest(),
            "linux-x86_64",
            ENGINE_ID,
            &|| false,
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(
            dl.calls.lock().unwrap()[0],
            ("https://github.com/a/b/engine.tar.gz".into(), 4)
        );
        assert_eq!(
            *store.installed.lock().unwrap(),
            vec![(
                ComponentKind::Engine,
                ENGINE_ID.to_string(),
                "4:aa".to_string()
            )]
        );
    }

    /// REQ-OCR-120
    #[test]
    fn install_refuses_a_url_outside_the_allow_list_before_downloading() {
        let store = FakeStore::default();
        let dl = downloader(Ok(vec![]));
        let err = install(
            &store,
            &dl,
            &manifest(),
            "linux-x86_64",
            "deu",
            &|| false,
            &mut |_, _| {},
        );
        assert_eq!(err, Err(DomainError::ComponentUrlNotAllowed));
        assert!(dl.calls.lock().unwrap().is_empty());
    }

    /// REQ-OCR-120
    #[test]
    fn install_refuses_a_component_without_artifact_for_this_platform() {
        let store = FakeStore::default();
        let dl = downloader(Ok(vec![]));
        let err = install(
            &store,
            &dl,
            &manifest(),
            "macos-aarch64",
            ENGINE_ID,
            &|| false,
            &mut |_, _| {},
        );
        assert_eq!(err, Err(DomainError::ComponentUnavailable));
        assert!(dl.calls.lock().unwrap().is_empty());
        let unknown = install(
            &store,
            &dl,
            &manifest(),
            "linux-x86_64",
            "xyz",
            &|| false,
            &mut |_, _| {},
        );
        assert_eq!(unknown, Err(DomainError::ComponentUnavailable));
    }

    /// REQ-OCR-120
    #[test]
    fn download_errors_stop_before_the_store() {
        let store = FakeStore::default();
        let dl = downloader(Err(DomainError::ComponentTooLarge));
        assert!(install(
            &store,
            &dl,
            &manifest(),
            "linux-x86_64",
            ENGINE_ID,
            &|| false,
            &mut |_, _| {}
        )
        .is_err());
        assert!(store.installed.lock().unwrap().is_empty());
    }

    /// REQ-OCR-130
    #[test]
    fn remove_uses_the_manifest_kind_and_rejects_unknown_ids() {
        let store = FakeStore::default();
        remove(&store, &manifest(), "linux-x86_64", "eng").unwrap();
        assert_eq!(*store.removed.lock().unwrap(), vec!["eng".to_string()]);
        assert_eq!(
            remove(&store, &manifest(), "linux-x86_64", "../x"),
            Err(DomainError::ComponentUnavailable)
        );
    }
}
