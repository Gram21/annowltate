#![allow(clippy::disallowed_methods)]

use crate::PdfiumEngine;
use std::path::Path;

pub(crate) fn engine() -> PdfiumEngine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap()
}

pub(crate) fn fixture(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read(root.join("fixtures").join(name)).unwrap()
}
