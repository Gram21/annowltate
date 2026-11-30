#![allow(clippy::disallowed_methods)]

//! Performance checks for REQ-NFR-20, -30, -40, -50 and REQ-OCR-80.
//! Run on the reference machine or CI with:
//! `cargo test -p annowltate-pdf --release -- --ignored perf_ --nocapture`
//! Timed checks assert `threshold x ANNOWLTATE_PERF_MARGIN` (default 2.0 for shared CI runners).
//! Set `ANNOWLTATE_PERF_MARGIN=1` to assert the requirement thresholds exactly.

use annowltate_domain::{Bitmap, DocId, Ocr, PdfEngine};
use annowltate_ocr::TesseractCli;
use annowltate_pdf::PdfiumEngine;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const PAGES: u32 = 1000;
const JUMPS: usize = 20;
const CI_MARGIN: f64 = 2.0;
static SERIAL: Mutex<()> = Mutex::new(());

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn engine() -> PdfiumEngine {
    PdfiumEngine::new(&root().join("vendor/pdfium/current")).unwrap()
}

fn margin() -> f64 {
    std::env::var("ANNOWLTATE_PERF_MARGIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CI_MARGIN)
}

fn large(pages: u32) -> Vec<u8> {
    let dir = root().join("target/fixtures");
    let path = dir.join(format!("large-{pages}p.pdf"));
    if !path.exists() {
        let python = ["python3", "python"]
            .into_iter()
            .find(|p| {
                Command::new(p)
                    .arg("--version")
                    .output()
                    .is_ok_and(|o| o.status.success())
            })
            .expect("python3 is needed to generate the performance fixture");
        let status = Command::new(python)
            .arg(root().join("scripts/fixtures/large_1000p.py"))
            .arg(&dir)
            .arg(pages.to_string())
            .status()
            .unwrap();
        assert!(status.success(), "fixture generator failed");
    }
    std::fs::read(path).unwrap()
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(root().join("fixtures").join(name)).unwrap()
}

fn timed(runs: usize, mut run: impl FnMut(usize) -> Duration) -> Vec<f64> {
    (0..=runs)
        .map(|i| run(i).as_secs_f64() * 1000.0)
        .skip(1)
        .collect()
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[s.len() / 2]
}

fn max(v: &[f64]) -> f64 {
    v.iter().copied().fold(0.0, f64::max)
}

fn check(id: &str, samples: &[f64], threshold_ms: f64) {
    let limit = threshold_ms * margin();
    let (med, worst) = (median(samples), max(samples));
    eprintln!(
        "{id}: median {med:.1} ms, max {worst:.1} ms, n={}, limit {limit:.0} ms (threshold {threshold_ms} ms, margin {})",
        samples.len(),
        margin()
    );
    assert!(med <= limit, "{id}: median {med:.1} ms above {limit:.0} ms");
}

fn view(
    e: &PdfiumEngine,
    id: DocId,
    page: u32,
    scale: f32,
) -> Result<Vec<Bitmap>, annowltate_domain::DomainError> {
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .into_iter()
        .map(|(x, y)| e.render_tile(id, page, scale, x, y))
        .collect()
}

/// Page of the i-th scroll jump. 997 is coprime with 1000, so the pages are distinct.
fn jump_page(i: usize) -> u32 {
    ((i as u32) * 997 + 13) % PAGES
}

fn jump(e: &PdfiumEngine, id: DocId, i: usize, scale: f32) -> Duration {
    let t = Instant::now();
    let tiles = view(e, id, jump_page(i), scale).unwrap();
    let elapsed = t.elapsed();
    assert!(
        tiles.iter().any(|b| b.rgba.iter().any(|&v| v != 255)),
        "rendered tiles are blank"
    );
    elapsed
}

/// REQ-NFR-20: open of the 1000-page document and its first tile within 500 ms.
#[test]
#[ignore = "benchmark, see docs/plan/testing.md#benchmarks"]
fn perf_first_page() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let e = engine();
    let bytes: Arc<[u8]> = large(PAGES).into();
    let samples = timed(10, |i| {
        let id = DocId(i as u64 + 1);
        let t = Instant::now();
        e.open(id, 0, "large-1000p.pdf", bytes.clone()).unwrap();
        e.render_tile(id, 0, 1.0, 0, 0).unwrap();
        let d = t.elapsed();
        e.close(id);
        d
    });
    check("NFR-20 first page", &samples, 500.0);
}

/// REQ-NFR-30: four full-scale tiles of a jumped-to page within 150 ms.
#[test]
#[ignore = "benchmark, see docs/plan/testing.md#benchmarks"]
fn perf_tile_after_jump() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let e = engine();
    let id = DocId(1);
    e.open(id, 0, "large-1000p.pdf", large(PAGES).into())
        .unwrap();
    let samples = timed(JUMPS, |i| jump(&e, id, i, 2.0));
    e.close(id);
    check("NFR-30 tile after jump", &samples, 150.0);
}

/// REQ-NFR-40: reopen of a 100-page document and its current-page tile within 300 ms.
#[test]
#[ignore = "benchmark, see docs/plan/testing.md#benchmarks"]
fn perf_reload_100_pages() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let e = engine();
    let id = DocId(1);
    let bytes: Arc<[u8]> = large(100).into();
    let samples = timed(10, |i| {
        let t = Instant::now();
        e.open(id, i as u32 + 1, "large-100p.pdf", bytes.clone())
            .unwrap();
        e.render_tile(id, 49, 1.0, 0, 0).unwrap();
        t.elapsed()
    });
    e.close(id);
    check("NFR-40 reload", &samples, 300.0);
}

#[cfg(unix)]
fn peak_rss_mb() -> f64 {
    // SAFETY: getrusage fills the zeroed struct on success and reads no other memory.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) }, 0);
    let kb_or_bytes = ru.ru_maxrss as f64;
    if cfg!(target_os = "macos") {
        kb_or_bytes / (1024.0 * 1024.0)
    } else {
        kb_or_bytes / 1024.0
    }
}

/// REQ-NFR-50: process peak RSS after scrolling through the 1000-page document stays below 400 MB.
/// The value is the process high-water mark. Run this test alone for a figure without earlier tests.
#[cfg(unix)]
#[test]
#[ignore = "benchmark, see docs/plan/testing.md#benchmarks"]
fn perf_memory_1000_pages() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let e = engine();
    let id = DocId(1);
    e.open(id, 0, "large-1000p.pdf", large(PAGES).into())
        .unwrap();
    for i in 0..JUMPS {
        jump(&e, id, i, 2.0);
    }
    e.close(id);
    let mb = peak_rss_mb();
    eprintln!("NFR-50 peak RSS: {mb:.0} MB (limit 400 MB, process high-water mark)");
    assert!(mb < 400.0, "peak RSS {mb:.0} MB above 400 MB");
}

/// REQ-OCR-80: tiles of the open document keep their latency while Tesseract recognizes two pages.
#[test]
#[ignore = "benchmark, see docs/plan/testing.md#benchmarks"]
fn perf_viewing_during_ocr() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let exe = root().join("vendor/tesseract/current/bin/tesseract");
    let data = root().join("vendor/tesseract/current/tessdata");
    assert!(
        exe.exists()
            && data.join("eng.traineddata").exists()
            && data.join("deu.traineddata").exists(),
        "bundled Tesseract missing, run make tesseract"
    );
    let ocr = TesseractCli {
        exe,
        tessdata: Some(data),
    };
    let langs = vec!["eng".to_string(), "deu".to_string()];
    let e = engine();
    let view_id = DocId(1);
    let scan_id = DocId(2);
    e.open(view_id, 0, "large-1000p.pdf", large(PAGES).into())
        .unwrap();
    e.open(
        scan_id,
        0,
        "scanned-en-de.pdf",
        fixture("scanned-en-de.pdf").into(),
    )
    .unwrap();
    let scale = |i: usize| if i.is_multiple_of(2) { 2.0 } else { 1.0 };
    let baseline = timed(JUMPS, |i| jump(&e, view_id, i, scale(i)));

    let done = AtomicBool::new(false);
    let during = thread::scope(|s| {
        let worker = s.spawn(|| {
            let result = annowltate_ocr::recognize_pages(
                &[0, 1],
                true,
                || false,
                |_| Ok(false),
                |p| ocr.recognize(&e.render(scan_id, p, 300.0 / 72.0)?, &langs),
                |_, _| {},
            );
            done.store(true, Ordering::SeqCst);
            result
        });
        let mut samples = Vec::new();
        while !done.load(Ordering::SeqCst) {
            let i = samples.len();
            samples.push(jump(&e, view_id, i, scale(i)).as_secs_f64() * 1000.0);
            thread::sleep(Duration::from_millis(50));
        }
        worker.join().unwrap().expect("OCR failed");
        samples
    });
    e.close(view_id);
    e.close(scan_id);
    eprintln!(
        "OCR-80 baseline median {:.1} ms; during OCR n={}",
        median(&baseline),
        during.len()
    );
    assert!(
        during.len() >= 5,
        "OCR finished before enough tiles were sampled"
    );
    check("OCR-80 tile during OCR", &during, 150.0);
}
