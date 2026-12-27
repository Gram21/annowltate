//! Composition of the on-demand OCR components: the pinned manifest, the HTTPS downloader, and the IPC commands.
use crate::state::{run_blocking, App, IpcError};
use annowltate_domain::components::{self, ComponentStore, Downloader, Manifest, OcrStatus};
use annowltate_domain::{DomainError, Result};
use annowltate_watch::FsComponents;
use serde::Serialize;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const MANIFEST: &str = include_str!("../ocr-components.json");
const MAX_REDIRECTS: usize = 5;
const PROGRESS_MIN_INTERVAL: Duration = Duration::from_millis(50);

fn manifest() -> Result<Manifest> {
    serde_json::from_str(MANIFEST).map_err(|_| DomainError::ComponentUnavailable)
}

fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

pub fn root(app: &AppHandle) -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("ANNOWLTATE_OCR_DIR") {
        return Ok(dir.into());
    }
    app.path()
        .app_data_dir()
        .map(|d| d.join("ocr"))
        .map_err(|e| DomainError::FileUnreadable(e.to_string()))
}

fn room_left(received: usize, incoming: usize, max_bytes: u64) -> Result<()> {
    if u64::try_from(received)
        .unwrap_or(u64::MAX)
        .saturating_add(incoming as u64)
        > max_bytes
    {
        return Err(DomainError::ComponentTooLarge);
    }
    Ok(())
}

fn redirect_ok(url: &str, hops: usize) -> bool {
    hops < MAX_REDIRECTS && components::check_url(url).is_ok()
}

struct Https {
    client: reqwest::blocking::Client,
}

impl Https {
    fn new() -> Result<Self> {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
        let client = reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if redirect_ok(attempt.url().as_str(), attempt.previous().len()) {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|e| DomainError::ComponentDownload(e.to_string()))?;
        Ok(Self { client })
    }
}

impl Downloader for Https {
    /// REQ-OCR-120
    fn fetch(
        &self,
        url: &str,
        max_bytes: u64,
        cancelled: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Vec<u8>> {
        let failed = |e: &dyn std::fmt::Display| DomainError::ComponentDownload(e.to_string());
        let mut res = self.client.get(url).send().map_err(|e| failed(&e))?;
        if !res.status().is_success() {
            return Err(failed(&res.status()));
        }
        let mut bytes = Vec::new();
        let mut buf = vec![0u8; 64 << 10];
        loop {
            if cancelled() {
                return Err(DomainError::ComponentCancelled);
            }
            let n = res.read(&mut buf).map_err(|e| failed(&e))?;
            if n == 0 {
                return Ok(bytes);
            }
            room_left(bytes.len(), n, max_bytes)?;
            bytes.extend_from_slice(&buf[..n]);
            progress(bytes.len() as u64, max_bytes);
        }
    }
}

#[derive(Serialize, Clone)]
struct Progress {
    id: String,
    done: u64,
    total: u64,
}

#[tauri::command]
pub fn components_status(app: AppHandle) -> std::result::Result<OcrStatus, IpcError> {
    let store = FsComponents(root(&app)?);
    Ok(components::status(
        &manifest()?,
        &platform(),
        &store.installed(),
    ))
}

#[tauri::command]
pub async fn components_install(
    app: AppHandle,
    ids: Vec<String>,
) -> std::result::Result<(), IpcError> {
    app.state::<App>()
        .components_cancel
        .store(false, Ordering::Relaxed);
    run_blocking(move || {
        let store = FsComponents(root(&app)?);
        let manifest = manifest()?;
        let https = Https::new()?;
        let plat = platform();
        let state = app.state::<App>();
        for id in &ids {
            let mut last_emit: Option<Instant> = None;
            components::install(
                &store,
                &https,
                &manifest,
                &plat,
                id,
                &|| state.components_cancel.load(Ordering::Relaxed),
                &mut |done, total| {
                    let now = Instant::now();
                    let due = last_emit
                        .is_none_or(|prev| now.duration_since(prev) >= PROGRESS_MIN_INTERVAL);
                    if due || done >= total {
                        last_emit = Some(now);
                        let _ = app.emit(
                            "ocr:component_progress",
                            Progress {
                                id: id.clone(),
                                done,
                                total,
                            },
                        );
                    }
                },
            )?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn components_remove(
    app: AppHandle,
    ids: Vec<String>,
) -> std::result::Result<(), IpcError> {
    run_blocking(move || {
        let store = FsComponents(root(&app)?);
        let manifest = manifest()?;
        let plat = platform();
        for id in &ids {
            components::remove(&store, &manifest, &plat, id)?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn components_cancel(app: AppHandle) {
    app.state::<App>()
        .components_cancel
        .store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use annowltate_domain::components::Component;

    fn shipped() -> Manifest {
        manifest().expect("shipped manifest parses")
    }

    /// REQ-OCR-120
    #[test]
    fn redirects_stay_on_https_allow_listed_hosts_and_are_capped() {
        assert!(redirect_ok("https://objects.githubusercontent.com/a", 1));
        assert!(!redirect_ok("https://evil.example/a", 1));
        assert!(!redirect_ok("http://github.com/a", 1));
        assert!(!redirect_ok("https://github.com/a", MAX_REDIRECTS));
    }

    /// REQ-OCR-120
    #[test]
    fn download_stops_at_the_pinned_size() {
        assert!(room_left(0, 10, 10).is_ok());
        assert_eq!(room_left(6, 5, 10), Err(DomainError::ComponentTooLarge));
        assert_eq!(
            room_left(usize::MAX, 1, u64::MAX - 1),
            Err(DomainError::ComponentTooLarge)
        );
    }

    /// REQ-OCR-120
    #[test]
    fn shipped_manifest_has_only_allow_listed_urls_and_an_entry_per_language() {
        let m = shipped();
        let urls: Vec<&Component> = m.engine.values().chain(m.languages.iter()).collect();
        for c in &urls {
            if c.sha256.is_some() {
                assert!(components::check_url(&c.url).is_ok(), "{}", c.url);
            }
        }
        for lang in [
            "osd", "eng", "deu", "fra", "spa", "ita", "por", "nld", "pol", "rus", "jpn", "chi_sim",
            "chi_tra", "ara", "hin",
        ] {
            assert!(m.languages.iter().any(|c| c.id == lang), "{lang}");
        }
    }
}
