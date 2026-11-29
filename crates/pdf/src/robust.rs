//! REQ-NFR-80: truncated and garbled input returns an error and never panics.
use crate::{annots, forms, meta, ocr, pages, pdfa};
use annowltate_domain::OcrWord;
use std::panic::{catch_unwind, AssertUnwindSafe};

const FIXTURES: [&[u8]; 6] = [
    include_bytes!("../../../fixtures/javascript-launch.pdf"),
    include_bytes!("../../../fixtures/multipage.pdf"),
    include_bytes!("../../../fixtures/outline.pdf"),
    include_bytes!("../../../fixtures/paper-a.pdf"),
    include_bytes!("../../../fixtures/pdfa-candidate-embedded.pdf"),
    include_bytes!("../../../fixtures/pdfa-candidate-unembedded.pdf"),
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn mutants(seed: &[u8]) -> Vec<Vec<u8>> {
    let n = seed.len();
    let step = (n / 64).max(1);
    let mut out: Vec<Vec<u8>> = (0..n)
        .step_by(step)
        .map(|cut| seed[..cut].to_vec())
        .collect();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..256 {
        let mut b = seed.to_vec();
        for _ in 0..=rng.below(8) {
            let i = rng.below(n);
            b[i] = rng.next() as u8;
        }
        out.push(b);
    }
    for _ in 0..32 {
        let mut b = seed.to_vec();
        let i = rng.below(n);
        let end = (i + 64).min(n);
        b[i..end].fill(if rng.next().is_multiple_of(2) {
            0
        } else {
            0xff
        });
        out.push(b);
    }
    out
}

type Call<'a> = (&'static str, Box<dyn Fn() + 'a>);

fn exercise(bytes: &[u8]) -> Vec<Call<'_>> {
    let word = OcrWord {
        text: "scan".into(),
        rect: [10.0, 10.0, 60.0, 20.0],
    };
    vec![
        (
            "page_count",
            Box::new(move || drop(pages::page_count(bytes))),
        ),
        (
            "rebuild",
            Box::new(move || drop(pages::rebuild(bytes, |n| (0..n).rev().collect()))),
        ),
        (
            "insert",
            Box::new(move || drop(pages::insert(bytes, 0, Some((bytes, &[]))))),
        ),
        ("metadata", Box::new(move || drop(meta::metadata(bytes)))),
        (
            "set_metadata",
            Box::new(move || drop(meta::set_metadata(bytes, &Default::default()))),
        ),
        (
            "has_digital_signature",
            Box::new(move || drop(meta::has_digital_signature(bytes))),
        ),
        (
            "form_fields",
            Box::new(move || drop(forms::fields(bytes, 0))),
        ),
        (
            "set_form_field",
            Box::new(move || drop(forms::set_field(bytes, 1, "v"))),
        ),
        (
            "annot_add",
            Box::new(move || {
                drop(annots::add(
                    bytes,
                    0,
                    &annots::Shape::Ink(vec![[0.0, 0.0], [5.0, 5.0]]),
                    [0.0, 0.0, 10.0, 10.0],
                    [0, 0, 0],
                    1.0,
                    1.0,
                    "",
                ))
            }),
        ),
        (
            "annot_move",
            Box::new(move || drop(annots::move_at(bytes, 0, 1.0, 1.0, 2.0, 2.0))),
        ),
        (
            "annot_remove",
            Box::new(move || drop(annots::remove_at(bytes, 0, 1.0, 1.0))),
        ),
        (
            "ocr_text_layer",
            Box::new(move || {
                drop(ocr::add_text_layer(
                    bytes,
                    0,
                    std::slice::from_ref(&word),
                    1.0,
                ))
            }),
        ),
        (
            "pdfa_check",
            Box::new(move || drop(pdfa::check(bytes, false))),
        ),
        (
            "pdfa_convert",
            Box::new(move || drop(pdfa::convert(bytes, false))),
        ),
        (
            "pdfa_claims",
            Box::new(move || {
                pdfa::claims_pdfa(bytes);
            }),
        ),
    ]
}

#[test]
fn garbled_fixtures_never_panic() {
    for fixture in FIXTURES {
        for input in mutants(fixture) {
            for (name, call) in exercise(&input) {
                if catch_unwind(AssertUnwindSafe(call)).is_err() {
                    panic!("{name} panicked on a {}-byte input", input.len());
                }
            }
        }
    }
}

#[test]
fn empty_input_is_an_error() {
    assert!(pages::page_count(&[]).is_err());
    assert!(pages::rebuild(&[], |_| vec![0]).is_err());
    assert!(meta::metadata(&[]).is_err());
    assert!(forms::fields(&[], 0).is_err());
    assert!(annots::add(&[], 0, &annots::Shape::Rect, [0.0; 4], [0; 3], 1.0, 1.0, "").is_err());
    assert!(ocr::add_text_layer(&[], 0, &[], 1.0).is_err());
}

#[test]
fn page_indices_outside_the_document_are_errors() {
    let bytes = FIXTURES[1];
    assert!(pages::rebuild(bytes, |_| vec![u32::MAX]).is_err());
    assert!(annots::add(
        bytes,
        u32::MAX,
        &annots::Shape::Rect,
        [0.0; 4],
        [0; 3],
        1.0,
        1.0,
        ""
    )
    .is_err());
    assert!(ocr::add_text_layer(bytes, u32::MAX, &[], 1.0).is_err());
}
