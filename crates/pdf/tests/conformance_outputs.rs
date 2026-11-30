#![allow(clippy::disallowed_methods)]

use annowltate_pdf::{
    add_annotation, form_fields, merge, metadata, pdfa_convert, rebuild, remove_under_marks,
    sanitize, set_form_field, set_metadata, touch_mod_date, Shape,
};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name),
    )
    .unwrap()
}

fn write(dir: &Path, name: &str, bytes: &[u8]) {
    std::fs::write(dir.join(name), bytes).unwrap();
}

#[test]
#[ignore]
fn writes_conformance_outputs() {
    let dir = PathBuf::from(
        std::env::var_os("CONFORMANCE_OUT_DIR")
            .expect("CONFORMANCE_OUT_DIR must name an existing directory"),
    );
    let multipage = fixture("multipage.pdf");
    let rect = [72.0, 72.0, 200.0, 60.0];

    let shapes = [
        ("annotate-rect", Shape::Rect),
        ("annotate-ellipse", Shape::Ellipse),
        (
            "annotate-ink",
            Shape::Ink(vec![[72.0, 300.0], [200.0, 360.0], [300.0, 320.0]]),
        ),
        ("annotate-note", Shape::Note("Conformance note".into())),
        (
            "annotate-freetext",
            Shape::FreeText("Conformance text".into()),
        ),
    ];
    for (name, shape) in &shapes {
        let out = add_annotation(
            &multipage,
            0,
            shape,
            rect,
            [255, 200, 0],
            2.0,
            0.5,
            "Conformance",
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        write(&dir, &format!("{name}.pdf"), &out);
    }

    let form = fixture("acroform.pdf");
    let text_field = form_fields(&form, 0)
        .unwrap()
        .into_iter()
        .find(|f| f.kind == "text")
        .expect("acroform.pdf has a text field on page 1");
    let filled = set_form_field(&form, text_field.id, "Conformance value").unwrap();
    write(&dir, "form-fill.pdf", &filled);

    let outline = fixture("outline.pdf");
    let marked = remove_under_marks(&outline, 0, &[rect], [0, 0, 0])
        .unwrap()
        .expect("outline.pdf allows exact redaction on page 1");
    write(&dir, "redact-marks.pdf", &marked);
    write(&dir, "redact-sanitize.pdf", &sanitize(&multipage).unwrap());

    let reversed = rebuild(&multipage, |n| (0..n).rev().collect()).unwrap();
    write(&dir, "page-reverse.pdf", &reversed);
    let paper = fixture("paper-a.pdf");
    write(
        &dir,
        "page-merge.pdf",
        &merge(&[&multipage, &paper]).unwrap(),
    );

    let values = [
        "Conformance title",
        "Conformance author",
        "Conformance subject",
        "conformance",
    ]
    .map(String::from);
    let meta = set_metadata(&multipage, &values).unwrap();
    assert_eq!(metadata(&meta).unwrap(), values);
    write(&dir, "metadata-set.pdf", &meta);
    write(
        &dir,
        "metadata-mod-date.pdf",
        &touch_mod_date(&meta, 1_700_000_000).unwrap(),
    );

    let candidate = fixture("pdfa-candidate-embedded.pdf");
    let (pdfa, _) = pdfa_convert(&candidate, false).expect("PDF/A-2b conversion");
    write(&dir, "pdfa-candidate-2b.pdf", &pdfa);
    let mut unicode = lopdf::Document::load_mem(&candidate).unwrap();
    let cmap = unicode.add_object(lopdf::Stream::new(
        lopdf::dictionary! {},
        b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfrange <00> <FF> <0000> endbfrange endcmap end end".to_vec(),
    ));
    let fonts: Vec<lopdf::ObjectId> = unicode
        .objects
        .iter()
        .filter(|(_, o)| {
            o.as_dict().is_ok_and(|d| {
                d.get(b"Type")
                    .and_then(|t| t.as_name())
                    .is_ok_and(|n| n == b"Font")
            })
        })
        .map(|(id, _)| *id)
        .collect();
    for id in fonts {
        unicode
            .get_dictionary_mut(id)
            .unwrap()
            .set("ToUnicode", cmap);
    }
    let mut with_unicode = Vec::new();
    unicode.save_to(&mut with_unicode).unwrap();
    let (pdfa_u, _) = pdfa_convert(&with_unicode, true).expect("PDF/A-2u conversion");
    write(&dir, "pdfa-candidate-2u.pdf", &pdfa_u);
    let (pdfa_js, _) = pdfa_convert(&fixture("javascript-launch.pdf"), false)
        .expect("PDF/A-2b conversion of JavaScript and launch content");
    write(&dir, "pdfa-javascript-2b.pdf", &pdfa_js);

    let foreign = fixture("mupdf-annotated.pdf");
    let added = add_annotation(
        &foreign,
        0,
        &Shape::Rect,
        rect,
        [255, 200, 0],
        2.0,
        0.5,
        "Conformance",
    )
    .expect("annotation on a MuPDF-written file");
    write(&dir, "annotate-on-mupdf.pdf", &added);
}
