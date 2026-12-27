//! REQ-NFR-80: truncated and garbled input returns an error and never panics.
use crate::{annots, forms, incremental, meta, ocr, pages, pdfa, xmp};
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

type Case = (&'static str, fn(&[u8]));

const CASES: &[Case] = &[
    ("page_count", |b| {
        let _ = pages::page_count(b);
    }),
    ("rebuild", |b| {
        let _ = pages::rebuild(b, |n| (0..n).rev().collect());
    }),
    ("insert", |b| {
        let _ = pages::insert(b, 0, Some((b, &[])));
    }),
    ("metadata", |b| {
        let _ = meta::metadata(b);
    }),
    ("set_metadata", |b| {
        let _ = meta::set_metadata(b, &Default::default());
    }),
    ("has_digital_signature", |b| {
        let _ = incremental::has_digital_signature(b);
    }),
    ("form_fields", |b| {
        let _ = forms::fields(b, 0);
    }),
    ("set_form_field", |b| {
        let _ = forms::set_field(b, 1, "v");
    }),
    ("annot_add", |b| {
        let _ = annots::add(
            b,
            0,
            &annots::Shape::Ink(vec![[0.0, 0.0], [5.0, 5.0]]),
            [0.0, 0.0, 10.0, 10.0],
            [0, 0, 0],
            1.0,
            1.0,
            "",
        );
    }),
    ("annot_move", |b| {
        let _ = annots::move_at(b, 0, 1.0, 1.0, 2.0, 2.0);
    }),
    ("annot_remove", |b| {
        let _ = annots::remove_at(b, 0, 1.0, 1.0);
    }),
    ("ocr_text_layer", |b| {
        let word = OcrWord {
            text: "scan".into(),
            rect: [10.0, 10.0, 60.0, 20.0],
        };
        let _ = ocr::add_text_layer(b, 0, std::slice::from_ref(&word), 1.0);
    }),
    ("pdfa_check", |b| {
        let _ = pdfa::check(b, false);
    }),
    ("pdfa_convert", |b| {
        let _ = pdfa::convert(b, false);
    }),
    ("pdfa_claims", |b| {
        let _ = xmp::claims_pdfa(b);
    }),
];

#[test]
fn garbled_fixtures_never_panic() {
    for fixture in FIXTURES {
        for input in mutants(fixture) {
            for &(name, call) in CASES {
                if catch_unwind(AssertUnwindSafe(|| call(&input))).is_err() {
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
