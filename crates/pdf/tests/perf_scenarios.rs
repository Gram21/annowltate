#![allow(clippy::disallowed_methods)]

//! Engine scenario timings. They cover the calls the app makes when a user opens a document,
//! scrolls, selects text, searches and edits. The tests print a table and assert nothing.
//! Run with:
//! `cargo test -p annowltate-pdf --release --test perf_scenarios -- --ignored --nocapture`
//! Set `ANNOWLTATE_PERF_RUNS` to change the sample count (default 5).

use annowltate_domain::{DocId, PdfEngine};
use annowltate_pdf::{add_annotation, all_form_fields, list_annotations, PdfiumEngine, Shape};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

const PAGES: u32 = 1000;
const TEXT_END: u32 = 0x7fff_ffff;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn engine() -> PdfiumEngine {
    PdfiumEngine::new(&root().join("vendor/pdfium/current")).unwrap()
}

fn runs() -> usize {
    std::env::var("ANNOWLTATE_PERF_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5)
}

fn large(pages: u32) -> Vec<u8> {
    let dir = root().join("target/fixtures");
    let path = dir.join(format!("large-{pages}p.pdf"));
    if !path.exists() {
        let status = Command::new("python3")
            .arg(root().join("scripts/fixtures/large_1000p.py"))
            .arg(&dir)
            .arg(pages.to_string())
            .status()
            .unwrap();
        assert!(status.success(), "fixture generator failed");
    }
    std::fs::read(path).unwrap()
}

fn fixture(name: &str) -> Arc<[u8]> {
    std::fs::read(root().join("fixtures").join(name))
        .unwrap()
        .into()
}

/// Runs `f` once unmeasured, then `runs()` times. Prints the median and the worst sample.
fn scenario(name: &str, mut f: impl FnMut(usize)) {
    f(0);
    let mut ms: Vec<f64> = (1..=runs())
        .map(|i| {
            let t = Instant::now();
            f(i);
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    eprintln!(
        "SCENARIO {name:<44} median {:>9.2} ms   max {:>9.2} ms   n={}",
        ms[ms.len() / 2],
        ms[ms.len() - 1],
        ms.len()
    );
}

fn open_large(e: &PdfiumEngine, id: u64) -> Arc<[u8]> {
    let bytes: Arc<[u8]> = large(PAGES).into();
    e.open(DocId(id), 1, "large-1000p.pdf", bytes.clone())
        .unwrap();
    bytes
}

#[test]
#[ignore = "benchmark"]
fn scenarios_open_and_render() {
    let e = engine();
    let big: Arc<[u8]> = large(PAGES).into();
    let mid: Arc<[u8]> = large(100).into();
    let paper = fixture("paper-a.pdf");
    scenario("open 1000 pages", |i| {
        e.open(DocId(1), i as u32, "b", big.clone()).unwrap();
    });
    scenario("open 100 pages", |i| {
        e.open(DocId(2), i as u32, "m", mid.clone()).unwrap();
    });
    scenario("open paper-a.pdf", |i| {
        e.open(DocId(3), i as u32, "p", paper.clone()).unwrap();
    });
    scenario("tile 1x page 500 (1000 pages)", |_| {
        e.render_tile(DocId(1), 500, 1.0, 0, 0).unwrap();
    });
    scenario("2x2 tiles scale 2 page 500 (1000 pages)", |_| {
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            e.render_tile(DocId(1), 500, 2.0, x, y).unwrap();
        }
    });
    scenario("tile 2x paper-a.pdf", |_| {
        e.render_tile(DocId(3), 0, 2.0, 0, 0).unwrap();
    });
}

#[test]
#[ignore = "benchmark"]
fn scenarios_text() {
    let e = engine();
    open_large(&e, 1);
    scenario("page text, 1 page (PageText mount)", |_| {
        e.text_span(DocId(1), 500, 0, TEXT_END).unwrap();
    });
    scenario("page text, all 1000 pages (doc open storm)", |_| {
        for p in 0..PAGES {
            e.text_span(DocId(1), p, 0, TEXT_END).unwrap();
        }
    });
    scenario("char_at one point (pointer down)", |_| {
        e.char_at(DocId(1), 500, [100.0, 100.0]).unwrap();
    });
    scenario("text_span rects of one line (selection drag)", |_| {
        e.text_span(DocId(1), 500, 20, 90).unwrap();
    });
    scenario("unit_bounds word (double click)", |_| {
        e.unit_bounds(DocId(1), 500, 100, annowltate_domain::TextUnit::Word)
            .unwrap();
    });
    scenario("search 'fox' 1000 pages", |_| {
        e.search(DocId(1), "fox", false).unwrap();
    });
    scenario("search 'Line 7 on page 99' 1000 pages", |_| {
        e.search(DocId(1), "Line 7 on page 99", true).unwrap();
    });
    scenario("links, 1 page", |_| {
        e.links(DocId(1), 500).unwrap();
    });
    scenario("outline", |_| {
        e.outline(DocId(1)).unwrap();
    });
}

#[test]
#[ignore = "benchmark"]
fn scenarios_edit() {
    let e = engine();
    let bytes = open_large(&e, 1);
    scenario("engine.save 1000 pages", |_| {
        e.save(DocId(1)).unwrap();
    });
    let add = |b: &[u8]| {
        add_annotation(
            b,
            500,
            &Shape::Rect,
            [100.0, 100.0, 80.0, 40.0],
            [255, 0, 0],
            2.0,
            1.0,
            "bench",
        )
        .unwrap()
    };
    scenario("add_annotation (lopdf) 1000 pages", |_| {
        add(&bytes);
    });
    scenario("annotate commit: save+add+reopen+1st tile", |i| {
        let before = e.save(DocId(1)).unwrap();
        let after = add(&before);
        e.open(DocId(1), i as u32 + 10, "b", after.into()).unwrap();
        e.render_tile(DocId(1), 500, 1.0, 0, 0).unwrap();
    });
    scenario("list_annotations (lopdf) 1000 pages", |_| {
        let saved = e.save(DocId(1)).unwrap();
        list_annotations(&saved).unwrap();
    });
    scenario("all_form_fields 1000 pages", |_| {
        all_form_fields(&bytes).unwrap();
    });
    scenario("undo: reopen 1000 pages + tile", |i| {
        e.open(DocId(1), i as u32 + 100, "b", bytes.clone())
            .unwrap();
        e.render_tile(DocId(1), 500, 1.0, 0, 0).unwrap();
    });
}
