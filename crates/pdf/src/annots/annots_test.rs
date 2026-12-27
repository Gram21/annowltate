#![allow(clippy::disallowed_methods)]
use super::appearance::{line_body, markup_body};
use super::images::{decode_png, jpeg};
use super::*;
use crate::util::{
    dict_floats as dnums, dict_floats as floats, escape, page_contents, page_resources,
    pdf_date_time as pdf_date, pdf_nums as nums, pdf_string,
};
use annowltate_domain::{DocId, MarkupKind, PdfEngine};
use lopdf::Stream;
use std::path::Path;

fn num(o: &Object) -> Option<f32> {
    o.as_float().ok()
}

fn span(v: [f32; 4]) -> (f32, f32) {
    (
        v.into_iter().fold(f32::MAX, f32::min),
        v.into_iter().fold(f32::MIN, f32::max),
    )
}

fn markup_quads(d: &Dictionary) -> Vec<[f32; 4]> {
    dnums(d, b"QuadPoints")
        .as_chunks::<8>()
        .0
        .iter()
        .map(|q| {
            let ((x0, x1), (y0, y1)) = (
                span([q[0], q[2], q[4], q[6]]),
                span([q[1], q[3], q[5], q[7]]),
            );
            [x0, y0, x1, y1]
        })
        .collect()
}

fn fixture() -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read(root.join("fixtures/multipage.pdf")).unwrap()
}

fn with_raw_annot(bytes: &[u8], page: u32, annot: Dictionary) -> Vec<u8> {
    let mut doc = Document::load_mem(bytes).unwrap();
    let page_id = *doc.get_pages().get(&(page + 1)).unwrap();
    let id = doc.add_object(annot);
    let page_dict = doc.get_dictionary_mut(page_id).unwrap();
    match page_dict.get(b"Annots").cloned() {
        Ok(Object::Reference(r)) => {
            if let Ok(Object::Array(a)) = doc.get_object_mut(r) {
                a.push(id.into());
            }
        }
        Ok(Object::Array(mut a)) => {
            a.push(id.into());
            page_dict.set("Annots", a);
        }
        _ => page_dict.set("Annots", vec![id.into()]),
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn markup(sub: &[u8], rect: [f32; 4]) -> Dictionary {
    let [x0, y0, x1, y1] = rect;
    dictionary! {
        "Type" => "Annot",
        "Subtype" => Object::Name(sub.to_vec()),
        "Rect" => nums(&rect),
        "QuadPoints" => nums(&[x0, y1, x1, y1, x0, y0, x1, y0]),
        "C" => nums(&[1.0, 1.0, 0.0]),
        "CA" => 1.0,
        "F" => 4,
    }
}

fn display_center(bytes: &[u8], page: u32, rect: [f32; 4]) -> (f32, f32) {
    let doc = Document::load_mem(bytes).unwrap();
    let g = geometry(&doc, *doc.get_pages().get(&(page + 1)).unwrap()).unwrap();
    g.unmap((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0)
}

fn is_popup_of_any(doc: &Document, o: &Object) -> bool {
    doc.dereference(o)
        .ok()
        .and_then(|(_, o)| o.as_dict().ok())
        .and_then(|d| d.get(b"Subtype").and_then(Object::as_name).ok())
        == Some(b"Popup")
}

fn last_annot(bytes: &[u8], page: u32) -> (Dictionary, Option<String>) {
    let doc = Document::load_mem(bytes).unwrap();
    let page_id = *doc.get_pages().get(&(page + 1)).unwrap();
    let annots = annots_of(&doc, page_id).unwrap();
    let Object::Reference(id) = annots.iter().rfind(|o| !is_popup_of_any(&doc, o)).unwrap() else {
        panic!("direct annotation");
    };
    let d = doc.get_dictionary(*id).unwrap().clone();
    let ap = d
        .get(b"AP")
        .and_then(Object::as_dict)
        .and_then(|a| a.get(b"N"))
        .ok()
        .map(|n| {
            let st = doc.dereference(n).unwrap().1.as_stream().unwrap().clone();
            String::from_utf8(st.decompressed_content().unwrap()).unwrap()
        });
    (d, ap)
}

/// REQ-ANN-100
#[test]
fn deleting_an_annotation_removes_its_popup() {
    let rect = [100.0, 500.0, 200.0, 520.0];
    let mut doc = Document::load_mem(&fixture()).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let parent = doc.add_object(markup(b"Highlight", rect));
    let popup = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Popup", "Parent" => parent,
        "Rect" => nums(&[300.0, 500.0, 400.0, 560.0]),
    });
    doc.get_dictionary_mut(page_id)
        .unwrap()
        .set("Annots", vec![parent.into(), popup.into()]);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    let (u, v) = display_center(&bytes, 1, rect);
    let out = remove_at(&bytes, 1, u, v).unwrap().unwrap();
    let doc = Document::load_mem(&out).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    assert!(annots_of(&doc, page_id).unwrap().is_empty());
}

/// REQ-ANN-50
#[test]
fn highlight_restyle_recolors_and_regenerates_appearance() {
    let rect = [100.0, 500.0, 200.0, 520.0];
    let bytes = with_raw_annot(&fixture(), 1, markup(b"Highlight", rect));
    let (u, v) = display_center(&bytes, 1, rect);
    let out = restyle_at(
        &bytes,
        1,
        u,
        v,
        Some([0, 0, 255]),
        Some(Some([9, 9, 9])),
        4.0,
        0.5,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&out, 1);
    assert_eq!(dnums(&d, b"C"), vec![0.0, 0.0, 1.0]);
    assert!((num(d.get(b"CA").unwrap()).unwrap() - 0.5).abs() < 1e-6);
    assert_eq!(dnums(&d, b"Rect"), rect.to_vec());
    assert!(d.get(b"IC").is_err(), "fill is only for shapes");
    assert!(d.get(b"BS").is_err(), "width is only for shapes");
    let ap = ap.unwrap();
    assert!(ap.starts_with("/GS gs"), "{ap}");
    assert!(ap.contains("0 0 1 rg 100 500 100 20 re f"), "{ap}");
}

/// REQ-ANN-20
#[test]
fn underline_strikeout_and_squiggly_appearances_follow_quads() {
    let rect = [100.0, 500.0, 200.0, 520.0];
    for sub in [&b"Underline"[..], b"StrikeOut", b"Squiggly"] {
        let bytes = with_raw_annot(&fixture(), 1, markup(sub, rect));
        let (u, v) = display_center(&bytes, 1, rect);
        let out = restyle_at(
            &bytes,
            1,
            u,
            v,
            Some([0, 128, 0]),
            None,
            4.0,
            1.0,
            None,
            None,
        )
        .unwrap()
        .unwrap();
        let (d, ap) = last_annot(&out, 1);
        assert_eq!(d.get(b"Subtype").unwrap().as_name().unwrap(), sub);
        assert_eq!(dnums(&d, b"Rect"), rect.to_vec());
        let ap = ap.unwrap();
        assert!(ap.contains("0 0.5019608 0 RG"), "{ap}");
        assert!(ap.trim_end().ends_with('S'), "{ap}");
        let segments = ap.matches(" l").count();
        if sub == b"Squiggly" {
            assert!(segments >= 25, "{ap}");
        } else {
            assert_eq!(segments, 1, "{ap}");
        }
    }
}

/// REQ-FRM-140
#[test]
fn square_fill_is_set_and_cleared_through_ic() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::Rect,
        [60.0, 300.0, 100.0, 50.0],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let filled = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        None,
        Some(Some([255, 255, 0])),
        2.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&filled, 1);
    assert_eq!(dnums(&d, b"IC"), vec![1.0, 1.0, 0.0]);
    let ap = ap.unwrap();
    assert!(ap.contains("1 1 0 rg"), "{ap}");
    assert!(ap.contains(" re b\n"), "{ap}");

    let kept = restyle_at(
        &filled,
        1,
        65.0,
        305.0,
        Some([0, 0, 255]),
        None,
        2.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (d, _) = last_annot(&kept, 1);
    assert_eq!(dnums(&d, b"IC"), vec![1.0, 1.0, 0.0]);

    let cleared = restyle_at(
        &filled,
        1,
        65.0,
        305.0,
        None,
        Some(None),
        2.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&cleared, 1);
    assert!(d.get(b"IC").is_err());
    let ap = ap.unwrap();
    assert!(!ap.contains("rg"), "{ap}");
    assert!(ap.contains(" re S\n"), "{ap}");
}

/// REQ-FRM-140
#[test]
fn circle_fill_closes_and_paints_the_path() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::Ellipse,
        [60.0, 300.0, 100.0, 50.0],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let out = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        None,
        Some(Some([0, 0, 255])),
        2.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (_, ap) = last_annot(&out, 1);
    let ap = ap.unwrap();
    assert!(ap.contains("0 0 1 rg"), "{ap}");
    assert!(ap.trim_end().ends_with("h b"), "{ap}");
}

/// REQ-FRM-140
#[test]
fn fill_is_ignored_for_ink() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::Ink(vec![[60.0, 300.0], [160.0, 350.0]]),
        [0.0, 0.0, 0.0, 0.0],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let out = restyle_at(
        &bytes,
        1,
        60.0,
        300.0,
        None,
        Some(Some([0, 0, 255])),
        2.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (d, _) = last_annot(&out, 1);
    assert!(d.get(b"IC").is_err());
}

/// REQ-FRM-100
#[test]
fn freetext_restyle_sets_the_font_size_and_keeps_color() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText("note".into()),
        [60.0, 300.0, 100.0, 50.0],
        [20, 20, 20],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let out = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        None,
        None,
        2.0,
        1.0,
        Some(20.0),
        None,
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&out, 1);
    assert_eq!(font_size(&d), 20.0);
    assert!(ap.unwrap().contains("/Helv 20 Tf"));
    assert_eq!(dnums(&d, b"C").len(), 3);
    let small = restyle_at(&out, 1, 65.0, 305.0, None, None, 2.0, 1.0, None, None)
        .unwrap()
        .unwrap();
    assert_eq!(font_size(&last_annot(&small, 1).0), 20.0);
}

/// REQ-FRM-100
#[test]
fn freetext_restyle_keeps_the_original_matrix() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText("note".into()),
        [60.0, 300.0, 100.0, 50.0],
        [20, 20, 20],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let old = {
        let doc = Document::load_mem(&bytes).unwrap();
        let page_id = *doc.get_pages().get(&2).unwrap();
        let annots = annots_of(&doc, page_id).unwrap();
        let Object::Reference(id) = annots.last().unwrap() else {
            panic!("direct annotation");
        };
        old_ap_matrix(&doc, doc.get_dictionary(*id).unwrap()).unwrap()
    };
    let out = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        Some([0, 0, 255]),
        None,
        2.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let doc = Document::load_mem(&out).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let annots = annots_of(&doc, page_id).unwrap();
    let Object::Reference(id) = annots.last().unwrap() else {
        panic!("direct annotation");
    };
    assert_eq!(
        old_ap_matrix(&doc, doc.get_dictionary(*id).unwrap()).unwrap(),
        old
    );
}

/// REQ-FRM-100
#[test]
fn freetext_border_color_is_set_kept_and_cleared() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText("note".into()),
        [60.0, 300.0, 100.0, 50.0],
        [20, 20, 20],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    assert!(free_text_border(&last_annot(&bytes, 1).0).is_none());
    let set = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        None,
        None,
        3.0,
        1.0,
        None,
        Some(Some([0, 0, 255])),
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&set, 1);
    assert_eq!(free_text_border(&d), Some([0.0, 0.0, 1.0]));
    assert_eq!(dnums(&d, b"C"), vec![20.0 / 255.0; 3]);
    assert_eq!(font_size(&d), DEFAULT_FONT_SIZE);
    assert!(ap.unwrap().contains("0 0 1 RG 3 w"));
    let kept = restyle_at(
        &set,
        1,
        65.0,
        305.0,
        Some([255, 0, 0]),
        None,
        3.0,
        1.0,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        free_text_border(&last_annot(&kept, 1).0),
        Some([0.0, 0.0, 1.0])
    );
    let cleared = restyle_at(
        &kept,
        1,
        65.0,
        305.0,
        None,
        None,
        3.0,
        1.0,
        None,
        Some(None),
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&cleared, 1);
    assert!(free_text_border(&d).is_none());
    assert!(!ap.unwrap().contains(" RG "));
}

/// REQ-FRM-100
#[test]
fn freetext_border_survives_a_contents_edit() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText("note".into()),
        [60.0, 300.0, 100.0, 50.0],
        [20, 20, 20],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let set = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        None,
        None,
        2.0,
        1.0,
        None,
        Some(Some([0, 0, 255])),
    )
    .unwrap()
    .unwrap();
    let index = list(&set)
        .unwrap()
        .iter()
        .position(|a| a.kind == "FreeText")
        .unwrap();
    let out = set_contents(&set, 1, index as u32, "other").unwrap();
    assert!(last_annot(&out, 1).1.unwrap().contains("0 0 1 RG"));
}

/// REQ-ANN-170
#[test]
fn note_color_and_position_are_editable() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::Note("hello".into()),
        [60.0, 300.0, 0.0, 0.0],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    assert!(last_annot(&bytes, 1)
        .1
        .unwrap()
        .contains("0.78431374 0 0 rg"));
    let out = restyle_at(
        &bytes,
        1,
        65.0,
        305.0,
        Some([0, 0, 255]),
        None,
        2.0,
        0.5,
        None,
        None,
    )
    .unwrap()
    .unwrap();
    let (d, ap) = last_annot(&out, 1);
    assert_eq!(dnums(&d, b"C"), vec![0.0, 0.0, 1.0]);
    assert_eq!(d.get(b"Subtype").unwrap().as_name().unwrap(), b"Text");
    assert!(ap.unwrap().contains("0 0 1 rg"));
    let before = dnums(&d, b"Rect");
    let moved = move_at(&out, 1, 65.0, 305.0, 30.0, 20.0).unwrap().unwrap();
    let after = dnums(&last_annot(&moved, 1).0, b"Rect");
    assert!((after[0] - before[0] - 30.0).abs() < 1e-3);
    assert!((after[1] - before[1] + 20.0).abs() < 1e-3);
}

/// REQ-ANN-70: a comment on a markup annotation is stored as its `Contents`.
#[test]
fn markup_comment_is_stored_and_listed() {
    let bytes = with_raw_annot(
        &fixture(),
        1,
        markup(b"Highlight", [100.0, 500.0, 200.0, 520.0]),
    );
    let index = list(&bytes).unwrap().last().unwrap().index;
    let out = set_contents(&bytes, 1, index, "check this").unwrap();
    let item = list(&out).unwrap().pop().unwrap();
    assert_eq!(item.kind, "Highlight");
    assert_eq!(item.contents, "check this");
    let out = set_contents(&out, 1, index, "edited").unwrap();
    assert_eq!(list(&out).unwrap().pop().unwrap().contents, "edited");
}

/// REQ-ANN-80: a sticky note is a `Text` annotation at the clicked point with its comment.
#[test]
fn sticky_note_is_created_at_the_click_point() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::Note("remember".into()),
        [60.0, 300.0, 24.0, 24.0],
        [255, 190, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let (d, ap) = last_annot(&bytes, 1);
    assert_eq!(d.get(b"Subtype").unwrap().as_name().unwrap(), b"Text");
    assert_eq!(text(&d, b"Contents"), "remember");
    assert!(ap.is_some());
    let item = list(&bytes).unwrap().pop().unwrap();
    assert!((item.rect[0] - 60.0).abs() < 0.5 && (item.rect[1] - 300.0).abs() < 0.5);
}

/// REQ-ANN-160: annotations of subtypes the application cannot edit are still listed.
#[test]
fn foreign_annotations_of_unknown_subtypes_are_listed() {
    let mut bytes = fixture();
    for sub in [&b"Polygon"[..], b"Caret", b"FileAttachment"] {
        let d = dictionary! {
            "Type" => "Annot",
            "Subtype" => Object::Name(sub.to_vec()),
            "Rect" => nums(&[100.0, 500.0, 160.0, 540.0]),
            "Contents" => Object::string_literal("foreign"),
        };
        bytes = with_raw_annot(&bytes, 1, d);
    }
    let items = list(&bytes).unwrap();
    for sub in ["Polygon", "Caret", "FileAttachment"] {
        let item = items.iter().find(|a| a.kind == sub).unwrap();
        assert!(!item.editable);
        assert_eq!(item.contents, "foreign");
    }
}

/// REQ-ANN-30, REQ-ANN-210: a markup over several lines writes one quadrilateral per line.
#[test]
fn markup_over_two_lines_writes_two_quads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let e = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    use annowltate_domain::{DocId, MarkupKind, PdfEngine};
    e.open(DocId(41), 1, "m", fixture().into()).unwrap();
    let lines = [[50.0, 50.0, 200.0, 12.0], [50.0, 70.0, 120.0, 12.0]];
    e.add_markup(
        DocId(41),
        1,
        MarkupKind::Highlight,
        &lines,
        [255, 235, 0],
        "",
    )
    .unwrap();
    let saved = e.save(DocId(41)).unwrap();
    let (d, _) = last_annot(&saved, 1);
    let quads = markup_quads(&d);
    assert_eq!(quads.len(), 2);
    assert!(quads[0][0] < quads[0][2]);
    assert!(quads[0][1] > quads[1][1]);
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for q in dnums(&d, b"QuadPoints").as_chunks::<8>().0 {
        assert!(near(q[0], q[4]) && near(q[2], q[6]));
        assert!(near(q[1], q[3]) && near(q[5], q[7]));
        assert!(q[0] < q[2] && q[5] < q[1]);
    }
}

/// REQ-ANN-150, REQ-ANN-200, REQ-ANN-220: a highlight written by the engine has the standard dictionary and a multiply appearance.
#[test]
fn highlight_written_by_the_engine_has_contents_and_appearance() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let e = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    use annowltate_domain::{DocId, MarkupKind, PdfEngine};
    e.open(DocId(42), 1, "h", fixture().into()).unwrap();
    e.add_markup(
        DocId(42),
        1,
        MarkupKind::Highlight,
        &[[50.0, 50.0, 200.0, 12.0]],
        [255, 235, 0],
        "Ada",
    )
    .unwrap();
    let saved = e.save(DocId(42)).unwrap();
    let (d, ap) = last_annot(&saved, 1);
    assert_eq!(d.get(b"Subtype").unwrap().as_name().unwrap(), b"Highlight");
    assert!(d.has(b"Contents"));
    assert_eq!(d.get(b"Type").unwrap().as_name().unwrap(), b"Annot");
    assert!(d.has(b"C") && d.has(b"CA"));
    assert_eq!(text(&d, b"T"), "Ada");
    assert!(text(&d, b"NM").starts_with("annowltate-"));
    assert!(text(&d, b"M").starts_with("D:"));
    assert_eq!(d.get(b"F").unwrap().as_i64().unwrap(), 4);
    let ap = ap.expect("normal appearance");
    assert!(ap.contains("/GS gs") && ap.contains(" rg "));
}

/// REQ-ANN-200: an engine highlight without an author is titled `Anonymous`.
#[test]
fn highlight_without_author_is_titled_anonymous() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let e = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    use annowltate_domain::{DocId, MarkupKind, PdfEngine};
    e.open(DocId(43), 1, "h", fixture().into()).unwrap();
    e.add_markup(
        DocId(43),
        1,
        MarkupKind::Highlight,
        &[[50.0, 50.0, 200.0, 12.0]],
        [255, 235, 0],
        "  ",
    )
    .unwrap();
    let saved = e.save(DocId(43)).unwrap();
    let (d, _) = last_annot(&saved, 1);
    assert_eq!(text(&d, b"T"), "Anonymous");
}

/// REQ-ANN-220: the box of an engine highlight covers every line it marks.
#[test]
fn two_line_highlight_box_covers_both_lines() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let e = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    use annowltate_domain::{DocId, MarkupKind, PdfEngine};
    e.open(DocId(45), 1, "h", fixture().into()).unwrap();
    let lines = [[50.0, 50.0, 200.0, 12.0], [50.0, 90.0, 120.0, 12.0]];
    e.add_markup(
        DocId(45),
        1,
        MarkupKind::Highlight,
        &lines,
        [255, 235, 0],
        "Ada",
    )
    .unwrap();
    let saved = e.save(DocId(45)).unwrap();
    let (d, _) = last_annot(&saved, 1);
    let rect = floats(&d, b"Rect");
    for q in markup_quads(&d) {
        assert!(rect[0] <= q[0] && rect[1] <= q[1] && rect[2] >= q[2] && rect[3] >= q[3]);
    }
}

/// REQ-ANN-180: annotations that a save does not change keep their dictionaries.
#[test]
fn unchanged_foreign_annotations_keep_their_dictionaries_on_save() {
    let source = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/annotated-foreign.pdf"),
    )
    .unwrap();
    let pages = Document::load_mem(&source).unwrap().get_pages().len() as u32;
    let page = (0..pages)
        .find(|&p| !page_dicts(&source, p).is_empty())
        .unwrap();
    let before = page_dicts(&source, page);
    assert!(before
        .iter()
        .any(|d| d.get(b"Subtype").unwrap().as_name().unwrap() == b"FileAttachment"));
    let out = add(
        &source,
        page,
        &Shape::Rect,
        [60.0, 100.0, 120.0, 40.0],
        [200, 0, 0],
        2.0,
        0.5,
        "Ada",
    )
    .unwrap();
    let after = page_dicts(&out, page);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(&after[..before.len()], &before[..]);
}

/// REQ-ANN-180: the engine save path keeps foreign annotations unchanged.
#[test]
fn foreign_annotations_survive_an_engine_save() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read(root.join("fixtures/annotated-foreign.pdf")).unwrap();
    let pages = Document::load_mem(&source).unwrap().get_pages().len() as u32;
    let page = (0..pages)
        .find(|&p| !page_dicts(&source, p).is_empty())
        .unwrap();
    let e = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    use annowltate_domain::{DocId, MarkupKind, PdfEngine};
    e.open(DocId(44), 1, "f", source.clone().into()).unwrap();
    e.add_markup(
        DocId(44),
        page,
        MarkupKind::Highlight,
        &[[50.0, 50.0, 200.0, 12.0]],
        [255, 235, 0],
        "Ada",
    )
    .unwrap();
    let saved = e.save(DocId(44)).unwrap();
    let before = page_dicts(&source, page);
    let after = page_dicts(&saved, page);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(&after[..before.len()], &before[..]);
}

/// REQ-ANN-210: markup on every page of a document with mixed sizes and rotations stays inside its page.
#[test]
fn markup_on_mixed_pages_stays_inside_each_page() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read(root.join("fixtures/mixed-pages.pdf")).unwrap();
    let e = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    use annowltate_domain::{DocId, MarkupKind, PdfEngine};
    e.open(DocId(46), 1, "mixed", source.into()).unwrap();
    for page in 0..4 {
        e.add_markup(
            DocId(46),
            page,
            MarkupKind::Highlight,
            &[[72.0, 100.0, 200.0, 14.0]],
            [255, 235, 0],
            "",
        )
        .unwrap();
    }
    let saved = e.save(DocId(46)).unwrap();
    let doc = Document::load_mem(&saved).unwrap();
    for page in 0..4 {
        let page_id = *doc.get_pages().get(&(page + 1)).unwrap();
        let g = geometry(&doc, page_id).unwrap();
        let (d, _) = last_annot(&saved, page);
        let quads = markup_quads(&d);
        assert_eq!(quads.len(), 1, "page {page}");
        let [x0, y0, x1, y1] = quads[0];
        assert!(
            x0 >= g.x0 - 0.5
                && y0 >= g.y0 - 0.5
                && x1 <= g.x0 + g.w + 0.5
                && y1 <= g.y0 + g.h + 0.5,
            "page {page}: {quads:?} outside the page box"
        );
        let (long, short) = ((x1 - x0).max(y1 - y0), (x1 - x0).min(y1 - y0));
        assert!(
            (long - 200.0).abs() < 0.5 && (short - 14.0).abs() < 0.5,
            "page {page}: {quads:?}"
        );
    }
}

/// REQ-ANN-260: annotations that Acrobat, Preview, Okular, Foxit and Zotero write are listed with kind and comment.
#[test]
fn annotations_written_by_other_readers_are_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cases: [(&str, &[(&str, &str)]); 5] = [
        (
            "acrobat",
            &[
                ("Highlight", "Check this claim"),
                ("Text", "Agreed"),
                ("Text", "Sticky note"),
                ("Ink", "Ink mark"),
                ("Stamp", "Approved"),
            ],
        ),
        (
            "preview",
            &[
                ("Highlight", "Highlighted in Preview"),
                ("Underline", "Underlined"),
                ("Text", "Preview note"),
                ("Square", ""),
                ("Circle", "Circle"),
            ],
        ),
        (
            "okular",
            &[
                ("Highlight", "Okular highlight"),
                ("Text", "Okular note"),
                ("FreeText", "Inline note"),
                ("Ink", "Okular ink"),
            ],
        ),
        (
            "foxit",
            &[
                ("Highlight", "Foxit highlight"),
                ("Text", "Foxit reply"),
                ("FreeText", "Typewriter text"),
                ("Square", ""),
                ("Circle", ""),
                ("Line", ""),
            ],
        ),
        (
            "zotero",
            &[
                ("Highlight", "Zotero highlight one"),
                ("Highlight", "Zotero highlight two"),
                ("Text", "Zotero note"),
            ],
        ),
    ];
    for (tool, expected) in cases {
        let bytes = std::fs::read(root.join(format!("fixtures/annotated-{tool}.pdf"))).unwrap();
        let listed: Vec<(String, String)> = list(&bytes)
            .unwrap()
            .into_iter()
            .map(|a| (a.kind, a.contents))
            .collect();
        let want: Vec<(String, String)> = expected
            .iter()
            .map(|(k, c)| (k.to_string(), c.to_string()))
            .collect();
        assert_eq!(listed, want, "{tool}");
    }
}

/// REQ-ANN-260: annotations that MuPDF and pdfTeX write are listed with kind, comment and author.
#[test]
fn annotations_written_by_mupdf_and_pdftex_are_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let check = |file: &str, expected: &[(&str, &str, &str)]| {
        let bytes = std::fs::read(root.join("fixtures").join(file)).unwrap();
        let listed: Vec<(String, String, String)> = list(&bytes)
            .unwrap()
            .into_iter()
            .map(|a| (a.kind, a.contents, a.author))
            .collect();
        let want: Vec<(String, String, String)> = expected
            .iter()
            .map(|(k, c, a)| (k.to_string(), c.to_string(), a.to_string()))
            .collect();
        assert_eq!(listed, want, "{file}");
    };
    check(
        "mupdf-annotated.pdf",
        &[
            ("Highlight", "Highlighted by MuPDF", "MuPDF Reader"),
            ("Underline", "Underlined by MuPDF", "MuPDF Reader"),
            ("Text", "MuPDF note", "MuPDF Reader"),
            ("Ink", "MuPDF ink", "MuPDF Reader"),
            ("Square", "MuPDF square", "MuPDF Reader"),
            ("Circle", "MuPDF circle", "MuPDF Reader"),
            ("FreeText", "MuPDF free text", "MuPDF Reader"),
        ],
    );
    check(
        "latex-annotated.pdf",
        &[
            ("Text", "LaTeX note", "TeX Writer"),
            ("Square", "LaTeX square", "TeX Writer"),
        ],
    );
}

/// REQ-FRM-150
#[test]
fn arrow_resize_keeps_both_heads_inside_the_rect() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::Line([[60.0, 300.0], [200.0, 340.0]], true),
        [0.0; 4],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let shrunk = resize_at(&bytes, 1, 65.0, 305.0, -150.0, -100.0)
        .unwrap()
        .unwrap();
    let (d, _) = last_annot(&shrunk, 1);
    let [x0, y0, x1, y1]: [f32; 4] = dnums(&d, b"Rect").try_into().unwrap();
    let reach = 6.0 + 3.0 * 2.0;
    for p in dnums(&d, b"L").chunks(2) {
        let (x, y) = (p[0], p[1]);
        assert!(
            x - reach >= x0 && x + reach <= x1 && y - reach >= y0 && y + reach <= y1,
            "end {p:?} outside rect {:?}",
            [x0, y0, x1, y1]
        );
    }
}

fn page_dicts(bytes: &[u8], page: u32) -> Vec<Dictionary> {
    let doc = Document::load_mem(bytes).unwrap();
    let page_id = *doc.get_pages().get(&(page + 1)).unwrap();
    annots_of(&doc, page_id)
        .unwrap()
        .iter()
        .map(|o| doc.dereference(o).unwrap().1.as_dict().unwrap().clone())
        .collect()
}

fn sample(shape: &Shape, author: &str) -> Vec<u8> {
    add(
        &fixture(),
        1,
        shape,
        [60.0, 100.0, 120.0, 40.0],
        [200, 0, 0],
        2.0,
        0.5,
        author,
    )
    .unwrap()
}

fn highlight_page() -> Vec<u8> {
    with_raw_annot(
        &fixture(),
        1,
        markup(b"Highlight", [100.0, 500.0, 200.0, 520.0]),
    )
}

/// REQ-ANN-110
#[test]
fn pdf_date_formats_utc_instants() {
    assert_eq!(pdf_date(UNIX_EPOCH), "D:19700101000000Z");
    let t = UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    assert_eq!(pdf_date(t), "D:20231114221320Z");
    let leap = UNIX_EPOCH + std::time::Duration::from_secs(1_709_164_800);
    assert_eq!(pdf_date(leap), "D:20240229000000Z");
}

/// REQ-ANN-110
#[test]
fn new_annotation_carries_author_and_creation_date() {
    let (d, _) = last_annot(&sample(&Shape::Rect, "Ada Löve"), 1);
    assert_eq!(text(&d, b"T"), "Ada Löve");
    for key in [&b"M"[..], b"CreationDate"] {
        let date = text(&d, key);
        assert!(date.starts_with("D:") && date.ends_with('Z'), "{date}");
    }
}

/// REQ-ANN-110
#[test]
fn changing_an_annotation_refreshes_its_modification_date() {
    let mut doc = Document::load_mem(&sample(&Shape::Rect, "Ada")).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let Object::Reference(id) = *annots_of(&doc, page_id).unwrap().last().unwrap() else {
        panic!("direct annotation");
    };
    let old = "D:20000101000000Z";
    doc.get_dictionary_mut(id)
        .unwrap()
        .set("M", Object::string_literal(old));
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    let (u, v) = display_center(
        &bytes,
        1,
        dnums(&last_annot(&bytes, 1).0, b"Rect").try_into().unwrap(),
    );
    let moved = move_at(&bytes, 1, u, v, 5.0, 5.0).unwrap().unwrap();
    let (d, _) = last_annot(&moved, 1);
    assert_ne!(text(&d, b"M"), old);
    assert_eq!(text(&d, b"T"), "Ada");
    let edited = set_contents(&bytes, 1, 0, "hi").unwrap();
    let (d, _) = last_annot(&edited, 1);
    assert_ne!(text(&d, b"M"), old);
}

/// REQ-ANN-150, REQ-ANN-200, REQ-ANN-220
#[test]
fn every_written_shape_has_the_standard_dictionary() {
    let shapes = [
        (Shape::Rect, "Square"),
        (Shape::Ellipse, "Circle"),
        (Shape::Line([[10.0, 10.0], [90.0, 50.0]], false), "Line"),
        (Shape::Ink(vec![[10.0, 10.0], [50.0, 60.0]]), "Ink"),
        (Shape::Note("n".into()), "Text"),
        (Shape::FreeText("f".into()), "FreeText"),
    ];
    let mut names = Vec::new();
    for (shape, sub) in shapes {
        let d = page_dicts(&sample(&shape, "Ada"), 1)[0].clone();
        assert_eq!(d.get(b"Type").unwrap().as_name().unwrap(), b"Annot");
        assert_eq!(
            d.get(b"Subtype").unwrap().as_name().unwrap(),
            sub.as_bytes()
        );
        for key in [
            &b"Rect"[..],
            b"C",
            b"CA",
            b"Contents",
            b"T",
            b"NM",
            b"M",
            b"F",
        ] {
            assert!(d.has(key), "{sub} lacks {}", String::from_utf8_lossy(key));
        }
        assert_eq!(dnums(&d, b"Rect").len(), 4);
        assert!(d
            .get(b"AP")
            .and_then(Object::as_dict)
            .and_then(|a| a.get(b"N"))
            .is_ok());
        names.push(text(&d, b"NM"));
    }
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all);
}

/// REQ-ANN-200
#[test]
fn annotations_written_in_a_row_have_unique_names() {
    let mut bytes = fixture();
    for _ in 0..5 {
        bytes = add(
            &bytes,
            1,
            &Shape::Rect,
            [10.0, 10.0, 20.0, 20.0],
            [0; 3],
            1.0,
            1.0,
            "A",
        )
        .unwrap();
    }
    let mut names: Vec<String> = page_dicts(&bytes, 1)
        .iter()
        .map(|d| text(d, b"NM"))
        .collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 5);
}

/// REQ-ANN-200
#[test]
fn stamp_last_names_an_engine_made_annotation() {
    let out = stamp_last(&highlight_page(), 1, "Ada").unwrap();
    let (d, _) = last_annot(&out, 1);
    assert_eq!(text(&d, b"T"), "Ada");
    assert!(text(&d, b"NM").starts_with("annowltate-"));
    assert!(text(&d, b"M").starts_with("D:"));
}

/// REQ-ANN-200
#[test]
fn stamped_image_annotation_has_name_and_author() {
    let mut png = Vec::new();
    let mut enc = png::Encoder::new(&mut png, 1, 1);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&[1, 2, 3])
        .unwrap();
    let bytes = add_image(&fixture(), 1, [10.0, 10.0, 50.0, 50.0], &png, "Ada").unwrap();
    let (d, _) = last_annot(&bytes, 1);
    assert_eq!(d.get(b"Subtype").unwrap().as_name().unwrap(), b"Stamp");
    assert_eq!(text(&d, b"T"), "Ada");
    assert!(d.has(b"NM") && d.has(b"M"));
}

fn parent_and_popup(bytes: &[u8]) -> (ObjectId, Dictionary, Dictionary) {
    let doc = Document::load_mem(bytes).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let annots = annots_of(&doc, page_id).unwrap();
    let ids: Vec<ObjectId> = annots.iter().map(|o| o.as_reference().unwrap()).collect();
    let parent = ids[ids.len() - 2];
    let popup = ids[ids.len() - 1];
    (
        parent,
        doc.get_dictionary(parent).unwrap().clone(),
        doc.get_dictionary(popup).unwrap().clone(),
    )
}

/// REQ-ANN-230
#[test]
fn note_is_written_with_linked_popup() {
    let bytes = sample(&Shape::Note("remember".into()), "Ada");
    let (parent, note, popup) = parent_and_popup(&bytes);
    assert_eq!(popup.get(b"Subtype").unwrap().as_name().unwrap(), b"Popup");
    assert_eq!(
        popup.get(b"Parent").unwrap().as_reference().unwrap(),
        parent
    );
    let link = note.get(b"Popup").unwrap().as_reference().unwrap();
    let doc = Document::load_mem(&bytes).unwrap();
    assert_eq!(doc.get_dictionary(link).unwrap(), &popup);
    assert_eq!(dnums(&popup, b"Rect").len(), 4);
}

/// REQ-ANN-90, REQ-ANN-95
#[test]
fn moving_or_resizing_a_note_keeps_popup_and_icon_in_step() {
    let bytes = sample(&Shape::Note("remember".into()), "Ada");
    let (_, before, _) = parent_and_popup(&bytes);
    let moved = move_at(&bytes, 1, 72.0, 112.0, 10.0, 20.0)
        .unwrap()
        .unwrap();
    let (_, note, popup) = parent_and_popup(&moved);
    let (r, p) = (dnums(&note, b"Rect"), dnums(&popup, b"Rect"));
    assert!((r[0] - dnums(&before, b"Rect")[0] - 10.0).abs() < 0.01);
    assert_eq!(p, vec![r[2], r[3] - 100.0, r[2] + 200.0, r[3]]);
    let grown = resize_at(&moved, 1, 82.0, 132.0, 10.0, 6.0)
        .unwrap()
        .unwrap();
    let (_, note, popup) = parent_and_popup(&grown);
    let r = dnums(&note, b"Rect");
    assert!(((r[2] - r[0]) - 34.0).abs() < 0.01 && ((r[3] - r[1]) - 30.0).abs() < 0.01);
    assert_eq!(dnums(&popup, b"Rect")[0], r[2]);
    let doc = Document::load_mem(&grown).unwrap();
    let ap = doc
        .get_object(
            note.get(b"AP")
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"N")
                .unwrap()
                .as_reference()
                .unwrap(),
        )
        .unwrap()
        .as_stream()
        .unwrap();
    assert_eq!(floats(&ap.dict, b"BBox"), vec![0.0, 0.0, 34.0, 30.0]);
}

/// REQ-ANN-230
#[test]
fn popup_stays_hidden_from_list_and_dies_with_its_note() {
    let bytes = sample(&Shape::Note("remember".into()), "Ada");
    let items = list(&bytes).unwrap();
    assert_eq!(items.len(), 1);
    let out = remove_index(&bytes, 1, items[0].index).unwrap();
    assert!(page_dicts(&out, 1).is_empty());
}

/// REQ-ANN-230
#[test]
fn comment_on_markup_adds_exactly_one_popup() {
    let once = set_contents(&highlight_page(), 1, 0, "first").unwrap();
    let twice = set_contents(&once, 1, 0, "second").unwrap();
    let (parent, annot, popup) = parent_and_popup(&twice);
    assert_eq!(page_dicts(&twice, 1).len(), 2);
    assert_eq!(
        popup.get(b"Parent").unwrap().as_reference().unwrap(),
        parent
    );
    assert!(annot.has(b"Popup"));
}

/// REQ-ANN-240
#[test]
fn reply_points_at_its_parent_with_reply_type() {
    let out = reply(&highlight_page(), 1, 0, "agreed", "Bob").unwrap();
    let doc = Document::load_mem(&out).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let parent = annots_of(&doc, page_id).unwrap()[0].as_reference().unwrap();
    let reply = page_dicts(&out, 1)[1].clone();
    assert_eq!(reply.get(b"Subtype").unwrap().as_name().unwrap(), b"Text");
    assert_eq!(reply.get(b"IRT").unwrap().as_reference().unwrap(), parent);
    assert_eq!(reply.get(b"RT").unwrap().as_name().unwrap(), b"R");
    assert_eq!(text(&reply, b"Contents"), "agreed");
    assert_eq!(text(&reply, b"T"), "Bob");
    assert!(reply.has(b"NM") && reply.has(b"Popup"));
}

/// REQ-ANN-200 REQ-ANN-240
#[test]
fn reply_without_author_writes_fallback_title() {
    let out = reply(&highlight_page(), 1, 0, "agreed", "  ").unwrap();
    let reply = page_dicts(&out, 1)[1].clone();
    assert_eq!(text(&reply, b"T"), "Anonymous");
}

/// REQ-ANN-240
#[test]
fn reply_to_link_or_missing_annotation_is_rejected() {
    assert!(reply(&highlight_page(), 1, 9, "x", "").is_err());
    let link = with_raw_annot(
        &fixture(),
        1,
        dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => nums(&[1.0, 2.0, 3.0, 4.0]) },
    );
    assert!(reply(&link, 1, 0, "x", "").is_err());
}

/// REQ-FRM-170, REQ-FRM-120, REQ-FRM-130, REQ-FRM-160
#[test]
fn shapes_and_free_text_are_saved_as_standard_annotations_with_appearances() {
    let cases = [
        (Shape::Rect, "Square"),
        (Shape::Ellipse, "Circle"),
        (Shape::FreeText("hi".into()), "FreeText"),
        (Shape::Ink(vec![[60.0, 300.0], [120.0, 340.0]]), "Ink"),
    ];
    for (shape, sub) in cases {
        let bytes = add(
            &fixture(),
            1,
            &shape,
            [60.0, 300.0, 140.0, 60.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let (d, ap) = last_annot(&bytes, 1);
        assert_eq!(
            d.get(b"Subtype").unwrap().as_name().unwrap(),
            sub.as_bytes()
        );
        assert!(ap.is_some_and(|a| !a.is_empty()), "{sub}");
    }
}

/// REQ-FRM-110: text outside Latin-1 survives in `/Contents`, the appearance marks it with `?`.
#[test]
fn non_latin_text_survives_in_contents() {
    let shapes = [
        Shape::Note("ab 日本".into()),
        Shape::FreeText("ab 日本".into()),
    ];
    for shape in &shapes {
        let bytes = add(
            &fixture(),
            1,
            shape,
            [60.0, 300.0, 140.0, 60.0],
            [20, 20, 20],
            1.0,
            1.0,
            "",
        )
        .unwrap();
        let items = list(&bytes).unwrap();
        assert!(items.iter().any(|a| a.contents == "ab 日本"));
    }
    let bytes = add(
        &fixture(),
        1,
        &shapes[1],
        [60.0, 300.0, 140.0, 60.0],
        [20, 20, 20],
        1.0,
        1.0,
        "",
    )
    .unwrap();
    assert!(last_annot(&bytes, 1).1.unwrap().contains("(ab ??) Tj"));
}

/// REQ-FRM-110
#[test]
fn free_text_keeps_german_characters_in_contents_and_appearance() {
    let text = "Grüße Äpfel Öl Übung ß";
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText(text.into()),
        [60.0, 300.0, 140.0, 60.0],
        [20, 20, 20],
        1.0,
        1.0,
        "",
    )
    .unwrap();
    assert_eq!(list(&bytes).unwrap().last().unwrap().contents, text);
    let doc = Document::load_mem(&bytes).unwrap();
    let (id, _) = doc
        .objects
        .iter()
        .find(|(_, o)| {
            o.as_stream().is_ok_and(|s| {
                s.dict
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|n| n == b"Form")
            })
        })
        .unwrap();
    let content = doc
        .get_object(*id)
        .unwrap()
        .as_stream()
        .unwrap()
        .content
        .clone();
    let has = |needle: &[u8]| content.windows(needle.len()).any(|w| w == needle);
    assert!(has(b"Gr\xfc\xdfe \xc4pfel \xd6l \xdcbung \xdf"));
}

fn last_of(doc: &Document, page: u32, sub: &str) -> ObjectId {
    let page_id = *doc.get_pages().get(&(page + 1)).unwrap();
    annots_of(doc, page_id)
        .unwrap()
        .iter()
        .rev()
        .map(|o| o.as_reference().unwrap())
        .find(|id| {
            doc.get_dictionary(*id)
                .and_then(|d| d.get(b"Subtype"))
                .and_then(Object::as_name)
                .is_ok_and(|s| s == sub.as_bytes())
        })
        .unwrap()
}

/// REQ-ANN-200: keys that every written annotation carries, read from the parsed file.
fn assert_standard_keys(doc: &Document, id: ObjectId, sub: &str) {
    let d = doc.get_dictionary(id).unwrap();
    assert_eq!(
        d.get(b"Type").and_then(Object::as_name).unwrap(),
        b"Annot",
        "{sub} Type"
    );
    assert_eq!(
        d.get(b"Subtype").and_then(Object::as_name).unwrap(),
        sub.as_bytes(),
        "{sub} Subtype"
    );
    assert_eq!(dnums(d, b"Rect").len(), 4, "{sub} Rect");
    assert!(
        d.get(b"F")
            .and_then(Object::as_i64)
            .is_ok_and(|f| f & 4 != 0),
        "{sub} F must set Print"
    );
    assert_eq!(dnums(d, b"C").len(), 3, "{sub} C");
    assert!(
        d.get(b"CA")
            .ok()
            .and_then(num)
            .is_some_and(|a| (0.0..=1.0).contains(&a)),
        "{sub} CA"
    );
    for key in ["Contents", "T", "NM", "M"] {
        assert!(
            d.get(key.as_bytes()).and_then(Object::as_str).is_ok(),
            "{sub} lacks {key}"
        );
    }
    let n = d
        .get(b"AP")
        .and_then(Object::as_dict)
        .and_then(|a| a.get(b"N"))
        .unwrap();
    let stream = doc.dereference(n).unwrap().1.as_stream().unwrap();
    assert_eq!(dnums(&stream.dict, b"BBox").len(), 4, "{sub} AP BBox");
}

/// REQ-ANN-210: text markup carries QuadPoints in groups of eight numbers.
fn assert_quads(d: &Dictionary, sub: &str, lines: usize) {
    let q = dnums(d, b"QuadPoints");
    assert_eq!(q.len(), 8 * lines, "{sub} QuadPoints");
}

/// REQ-ANN-230: a note always has a Popup. Markup has one when it has a comment.
fn assert_popup(doc: &Document, id: ObjectId, sub: &str, has_comment: bool) {
    let d = doc.get_dictionary(id).unwrap();
    let popup = d.get(b"Popup").and_then(Object::as_reference);
    if sub == "Text" || has_comment {
        let p = doc.get_dictionary(popup.expect("popup")).unwrap();
        assert_eq!(
            p.get(b"Subtype").and_then(Object::as_name).unwrap(),
            b"Popup"
        );
        assert_eq!(p.get(b"Parent").and_then(Object::as_reference).unwrap(), id);
    }
}

/// REQ-ANN-200, REQ-ANN-220: every shape the application writes has the standard keys and `/AP /N`.
#[test]
fn written_shapes_have_standard_keys_and_appearance() {
    let cases = [
        (Shape::Rect, "Square"),
        (Shape::Ellipse, "Circle"),
        (Shape::Line([[10.0, 10.0], [90.0, 50.0]], false), "Line"),
        (Shape::Line([[10.0, 10.0], [90.0, 50.0]], true), "Line"),
        (Shape::Ink(vec![[10.0, 10.0], [50.0, 60.0]]), "Ink"),
        (Shape::Note("n".into()), "Text"),
        (Shape::FreeText("f".into()), "FreeText"),
    ];
    for (shape, sub) in cases {
        let doc = Document::load_mem(&sample(&shape, "Ada")).unwrap();
        let id = last_of(&doc, 1, sub);
        assert_standard_keys(&doc, id, sub);
        assert_popup(&doc, id, sub, false);
    }
}

/// REQ-ANN-200, REQ-ANN-210, REQ-ANN-220: the engine text markups keep the standard keys.
#[test]
fn written_markups_have_standard_keys_quads_and_appearance() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let engine = crate::PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
    let bytes = fixture();
    let two_lines = [[100.0, 100.0, 200.0, 14.0], [100.0, 120.0, 150.0, 14.0]];
    for (i, (kind, sub)) in [
        (MarkupKind::Highlight, "Highlight"),
        (MarkupKind::Underline, "Underline"),
        (MarkupKind::Strikeout, "StrikeOut"),
    ]
    .into_iter()
    .enumerate()
    {
        let id = DocId(900 + i as u64);
        engine.open(id, 0, "m", bytes.clone().into()).unwrap();
        engine
            .add_markup(id, 1, kind, &two_lines, [255, 200, 0], "Ada")
            .unwrap();
        let saved = engine.save(id).unwrap();
        engine.close(id);
        let doc = Document::load_mem(&saved).unwrap();
        let annot = last_of(&doc, 1, sub);
        assert_standard_keys(&doc, annot, sub);
        assert_quads(doc.get_dictionary(annot).unwrap(), sub, 2);
        assert_popup(&doc, annot, sub, false);
    }
}

/// REQ-ANN-250: the saved file alone holds the annotations, with no sidecar next to it.
#[test]
fn saved_annotations_live_inside_the_pdf_alone() {
    let base = std::env::temp_dir().join(format!("annowltate-ann250-{}", std::process::id()));
    let (saved_dir, copy_dir) = (base.join("saved"), base.join("elsewhere"));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&saved_dir).unwrap();
    std::fs::create_dir_all(&copy_dir).unwrap();

    let mut bytes = add(
        &fixture(),
        1,
        &Shape::Rect,
        [60.0, 100.0, 120.0, 40.0],
        [200, 0, 0],
        2.0,
        1.0,
        "Ada",
    )
    .unwrap();
    bytes = add(
        &bytes,
        1,
        &Shape::Note("n".into()),
        [60.0, 300.0, 20.0, 20.0],
        [0, 0, 200],
        1.0,
        1.0,
        "Ada",
    )
    .unwrap();
    bytes = add(
        &bytes,
        1,
        &Shape::FreeText("f".into()),
        [60.0, 400.0, 140.0, 60.0],
        [20, 20, 20],
        1.0,
        1.0,
        "Ada",
    )
    .unwrap();

    let file = "annotated.pdf";
    std::fs::write(saved_dir.join(file), &bytes).unwrap();
    let names: Vec<String> = std::fs::read_dir(&saved_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, [file]);

    std::fs::copy(saved_dir.join(file), copy_dir.join(file)).unwrap();
    let reopened = std::fs::read(copy_dir.join(file)).unwrap();
    let kinds: Vec<String> = list(&reopened)
        .unwrap()
        .into_iter()
        .map(|a| a.kind)
        .collect();
    assert_eq!(kinds, ["Square", "Text", "FreeText"]);

    let _ = std::fs::remove_dir_all(&base);
}

fn numbers(s: &str) -> Vec<f32> {
    s.split_whitespace()
        .filter_map(|t| t.parse().ok())
        .collect()
}

fn assert_near(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{got:?} != {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-3, "{got:?} != {want:?}");
    }
}

fn display_of(bytes: &[u8], page: u32, x: f32, y: f32) -> (f32, f32) {
    let doc = Document::load_mem(bytes).unwrap();
    geometry(&doc, *doc.get_pages().get(&(page + 1)).unwrap())
        .unwrap()
        .unmap(x, y)
}

fn subtypes(bytes: &[u8], page: u32) -> Vec<String> {
    page_dicts(bytes, page)
        .iter()
        .map(|d| {
            String::from_utf8_lossy(d.get(b"Subtype").and_then(Object::as_name).unwrap())
                .into_owned()
        })
        .collect()
}

fn last_ap_dict(bytes: &[u8], page: u32) -> Dictionary {
    let doc = Document::load_mem(bytes).unwrap();
    let (d, _) = last_annot(bytes, page);
    let n = d
        .get(b"AP")
        .and_then(Object::as_dict)
        .and_then(|a| a.get(b"N"))
        .unwrap();
    doc.dereference(n)
        .unwrap()
        .1
        .as_stream()
        .unwrap()
        .dict
        .clone()
}

fn appearance_of(d: &Dictionary) -> (String, Dictionary) {
    let mut doc = Document::new();
    let Some(Object::Reference(id)) = appearance(&mut doc, d).unwrap() else {
        panic!("no appearance");
    };
    let st = doc.get_object(id).unwrap().as_stream().unwrap().clone();
    (
        String::from_utf8(st.decompressed_content().unwrap()).unwrap(),
        st.dict,
    )
}

fn form_count(bytes: &[u8]) -> usize {
    Document::load_mem(bytes)
        .unwrap()
        .objects
        .values()
        .filter(|o| {
            o.as_stream().is_ok_and(|s| {
                s.dict
                    .get(b"Subtype")
                    .and_then(Object::as_name)
                    .is_ok_and(|n| n == b"Form")
            })
        })
        .count()
}

fn with_annots_at(bytes: &[u8], page: u32, annots: Vec<Dictionary>, indirect: bool) -> Vec<u8> {
    let mut doc = Document::load_mem(bytes).unwrap();
    let page_id = *doc.get_pages().get(&(page + 1)).unwrap();
    let ids: Vec<Object> = annots
        .into_iter()
        .map(|d| doc.add_object(d).into())
        .collect();
    let annots = if indirect {
        Object::Reference(doc.add_object(Object::Array(ids)))
    } else {
        Object::Array(ids)
    };
    doc.get_dictionary_mut(page_id)
        .unwrap()
        .set("Annots", annots);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn png_bytes(w: u32, h: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(depth);
        enc.write_header().unwrap().write_image_data(data).unwrap();
    }
    out
}

fn jpeg_bytes(width: u16, height: u16, components: u8) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
    v.extend(height.to_be_bytes());
    v.extend(width.to_be_bytes());
    v.push(components);
    v.extend([0u8; 9]);
    v
}

#[test]
fn crop_box_only_limits_the_shown_area_when_it_overlaps_the_media() {
    let cases = [
        ([100.0, 100.0, 300.0, 300.0], [100.0, 100.0, 300.0, 300.0]),
        ([500.0, 700.0, 700.0, 900.0], [500.0, 700.0, 612.0, 792.0]),
        ([700.0, 100.0, 800.0, 200.0], [0.0, 0.0, 612.0, 792.0]),
        ([612.0, 100.0, 700.0, 200.0], [0.0, 0.0, 612.0, 792.0]),
        ([100.0, 800.0, 300.0, 900.0], [0.0, 0.0, 612.0, 792.0]),
        ([100.0, 792.0, 300.0, 900.0], [0.0, 0.0, 612.0, 792.0]),
    ];
    for (crop, shown) in cases {
        let mut doc = Document::load_mem(&fixture()).unwrap();
        let page_id = *doc.get_pages().get(&2).unwrap();
        let page = doc.get_dictionary_mut(page_id).unwrap();
        page.set("MediaBox", nums(&[0.0, 0.0, 612.0, 792.0]));
        page.set("CropBox", nums(&crop));
        let g = geometry(&doc, page_id).unwrap();
        assert_eq!([g.x0, g.y0, g.x0 + g.w, g.y0 + g.h], shown, "crop {crop:?}");
    }
}

#[test]
fn pdf_string_keeps_latin1_and_masks_wider_characters() {
    assert_eq!(pdf_string("ÿĀ"), vec![0xFF, b'?']);
}

#[test]
fn escape_backslashes_delimiters_and_folds_line_breaks() {
    assert_eq!(escape(b"a(b)c\\d"), b"a\\(b\\)c\\\\d".to_vec());
    assert_eq!(escape(b"x\r\ny"), b"x  y".to_vec());
}

#[test]
fn underline_strikeout_and_highlight_draw_inside_the_quad() {
    let quad = [100.0, 514.0, 200.0, 514.0, 100.0, 500.0, 200.0, 500.0];
    assert_eq!(
        markup_body(b"Underline", &[quad], [0.0, 0.0, 1.0]),
        "0 0 1 RG 1 w 100 500.5 m 200 500.5 l S\n"
    );
    assert_eq!(
        markup_body(b"StrikeOut", &[quad], [0.0, 0.0, 1.0]),
        "0 0 1 RG 1 w 100 507 m 200 507 l S\n"
    );
    assert_eq!(
        markup_body(b"Highlight", &[quad], [0.0, 0.0, 1.0]),
        "0 0 1 rg 100 500 100 14 re f\n"
    );
}

#[test]
fn markup_line_follows_the_quad_direction() {
    let flat = [100.0, 514.0, 200.0, 514.0, 100.0, 500.0, 200.0, 500.0];
    let degenerate = [100.0, 514.0, 100.0, 514.0, 100.0, 500.0, 200.0, 500.0];
    let rotated = [100.0, 500.0, 100.0, 600.0, 114.0, 500.0, 114.0, 600.0];
    assert_eq!(
        markup_body(b"Underline", &[degenerate], [0.0, 0.0, 1.0]),
        markup_body(b"Underline", &[flat], [0.0, 0.0, 1.0])
    );
    assert_eq!(
        markup_body(b"Underline", &[rotated], [0.0, 0.0, 0.0]),
        "0 0 0 RG 1 w 113.5 500 m 113.5 600 l S\n"
    );
}

#[test]
fn squiggle_zigzags_between_the_baseline_and_the_amplitude() {
    let quad = [100.0, 514.0, 200.0, 514.0, 100.0, 500.0, 200.0, 500.0];
    let body = markup_body(b"Squiggly", &[quad], [0.0, 0.0, 1.0]);
    assert!(body.starts_with("0 0 1 RG 1 w 100 500 m 102.33"), "{body}");
    assert_eq!(body.matches(" l ").count(), 43, "{body}");
    assert!(body.ends_with("200 501.75 l S\n"), "{body}");
}

#[test]
fn font_size_reads_the_da_string_and_ignores_zero() {
    let da = |s: &str| dictionary! { "DA" => Object::string_literal(s) };
    assert_eq!(font_size(&da("/Helv 9.5 Tf 0 0 0 rg")), 9.5);
    assert_eq!(font_size(&da("/Helv 0 Tf 0 0 0 rg")), DEFAULT_FONT_SIZE);
    assert_eq!(font_size(&Dictionary::new()), DEFAULT_FONT_SIZE);
}

#[test]
fn only_an_open_arrow_end_style_counts_as_arrow() {
    let le = |second: &[u8]| {
        dictionary! { "LE" => vec![Object::Name(b"None".to_vec()), Object::Name(second.to_vec())] }
    };
    assert!(is_arrow(&le(b"OpenArrow")));
    assert!(!is_arrow(&le(b"None")));
    assert!(!is_arrow(&Dictionary::new()));
}

#[test]
fn arrow_head_has_two_barbs_of_the_stroke_scaled_length() {
    let body = line_body([(0.0, 0.0), (20.0, 0.0)], true, 2.0, [0.0; 3]);
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(lines.len(), 3, "{body}");
    assert_eq!(lines[0], "0 0 0 RG 2 w 1 J 0 0 m 20 0 l S");
    let barbs = [[9.6077, 6.0], [9.6077, -6.0]];
    for (line, want) in lines[1..].iter().zip(barbs) {
        let p = numbers(line);
        assert_near(&p[..2], &[20.0, 0.0]);
        assert_near(&p[2..4], &want);
    }
}

#[test]
fn arrow_barbs_open_thirty_degrees_away_from_the_line_at_any_angle() {
    let (start, tip) = ((10.0f32, 30.0f32), (40.0f32, 5.0f32));
    let body = line_body([start, tip], true, 1.0, [0.0; 3]);
    let len = (start.0 - tip.0).hypot(start.1 - tip.1);
    let back = [(start.0 - tip.0) / len, (start.1 - tip.1) / len];
    for line in body.lines().skip(1) {
        let p = numbers(line);
        let barb = [p[2] - tip.0, p[3] - tip.1];
        let reach = barb[0].hypot(barb[1]);
        assert!((reach - 9.0).abs() < 1e-3, "{line}");
        let cos = (barb[0] * back[0] + barb[1] * back[1]) / reach;
        assert!((cos - 0.8660254).abs() < 1e-4, "{line}");
    }
}

#[test]
fn free_text_stream_lays_out_one_line_per_text_line_from_the_top() {
    let mut doc = Document::with_version("1.5");
    let d = dictionary! {
        "Subtype" => "FreeText",
        "Contents" => Object::string_literal("ab\ncd"),
        "Rect" => nums(&[0.0, 0.0, 100.0, 50.0]),
        "C" => nums(&[1.0, 0.0, 0.0]),
        "DA" => Object::string_literal("/Helv 10 Tf 1 0 0 rg"),
    };
    let Some(Object::Reference(id)) = appearance(&mut doc, &d).unwrap() else {
        panic!("expected FreeText appearance stream");
    };
    set_matrix(&mut doc, id, [1.0, 0.0, 0.0, 1.0, 5.0, 6.0]);
    let st = doc.get_object(id).unwrap().as_stream().unwrap();
    assert_eq!(
        String::from_utf8(st.content.clone()).unwrap(),
        "BT /Helv 10 Tf 1 0 0 rg 12 TL 2 38 Td\n(ab) Tj T*\n(cd) Tj T*\nET"
    );
    assert_eq!(dnums(&st.dict, b"BBox"), vec![0.0, 0.0, 100.0, 50.0]);
    assert_eq!(
        dnums(&st.dict, b"Matrix"),
        vec![1.0, 0.0, 0.0, 1.0, 5.0, 6.0]
    );
}

/// REQ-ANN-70, REQ-ANN-220: editing FreeText contents preserves `/CA` opacity and deletes the old `/AP /N` stream.
#[test]
fn set_contents_on_freetext_preserves_opacity_and_removes_old_ap() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText("before".into()),
        [60.0, 300.0, 100.0, 50.0],
        [20, 40, 60],
        1.0,
        0.5,
        "Ada",
    )
    .unwrap();
    let doc_before = Document::load_mem(&bytes).unwrap();
    let (annot_before, _) = last_annot(&bytes, 1);
    let old_ap_id = annot_before
        .get(b"AP")
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"N")
        .unwrap()
        .as_reference()
        .unwrap();
    let idx = list(&bytes).unwrap().last().unwrap().index;
    let updated = set_contents(&bytes, 1, idx, "after").unwrap();
    let doc_after = Document::load_mem(&updated).unwrap();
    assert!(!doc_after.objects.contains_key(&old_ap_id));
    assert!(doc_before.objects.contains_key(&old_ap_id));
    let (annot_after, _) = last_annot(&updated, 1);
    let new_ap_id = annot_after
        .get(b"AP")
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"N")
        .unwrap()
        .as_reference()
        .unwrap();
    let st = doc_after
        .get_object(new_ap_id)
        .unwrap()
        .as_stream()
        .unwrap();
    let body = String::from_utf8(st.decompressed_content().unwrap()).unwrap();
    assert!(body.contains("/GS gs"), "{body}");
    assert!(body.contains("(after) Tj"), "{body}");
}

#[test]
fn old_appearance_matrix_is_the_stored_form_matrix() {
    let bytes = add(
        &fixture(),
        1,
        &Shape::FreeText("note".into()),
        [60.0, 300.0, 100.0, 50.0],
        [20, 20, 20],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let doc = Document::load_mem(&bytes).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let id = last_of(&doc, 1, "FreeText");
    let want = geometry(&doc, page_id)
        .unwrap()
        .form_matrix(60.0, 300.0, 50.0);
    assert_eq!(
        old_ap_matrix(&doc, doc.get_dictionary(id).unwrap()),
        Some(want)
    );
}

#[test]
fn square_and_circle_appearances_follow_the_rect_and_border_width() {
    let square = dictionary! {
        "Subtype" => "Square",
        "Rect" => nums(&[10.0, 20.0, 110.0, 70.0]),
        "C" => nums(&[1.0, 0.0, 0.0]),
        "BS" => dictionary! { "W" => 2.0 },
    };
    let (body, dict) = appearance_of(&square);
    assert_eq!(body, "1 0 0 RG 2 w 11 21 98 48 re S\n");
    assert_eq!(dnums(&dict, b"BBox"), vec![10.0, 20.0, 110.0, 70.0]);
    let mut filled = square.clone();
    filled.set("IC", nums(&[0.0, 1.0, 0.0]));
    assert_eq!(
        appearance_of(&filled).0,
        "0 1 0 rg 1 0 0 RG 2 w 11 21 98 48 re b\n"
    );

    let circle = dictionary! {
        "Subtype" => "Circle",
        "Rect" => nums(&[0.0, 0.0, 100.0, 100.0]),
        "C" => nums(&[0.0, 0.0, 0.0]),
        "BS" => dictionary! { "W" => 2.0 },
    };
    let (body, _) = appearance_of(&circle);
    let path = numbers(&body);
    assert_near(
        &path[4..],
        &[
            99.0, 50.0, 99.0, 77.0627, 77.0627, 99.0, 50.0, 99.0, 22.9373, 99.0, 1.0, 77.0627, 1.0,
            50.0, 1.0, 22.9373, 22.9373, 1.0, 50.0, 1.0, 77.0627, 1.0, 99.0, 22.9373, 99.0, 50.0,
        ],
    );
    assert!(body.ends_with("c h S\n"), "{body}");
}

#[test]
fn note_ink_line_and_free_text_appearances_have_their_own_streams() {
    let note = dictionary! {
        "Subtype" => "Text",
        "Rect" => nums(&[0.0, 0.0, 24.0, 24.0]),
        "C" => nums(&[0.0, 0.0, 0.0]),
    };
    let (body, dict) = appearance_of(&note);
    assert_eq!(body, "0 0 0 rg 0 0 0 RG 1 w 0.5 0.5 23 23 re b\n");
    assert_eq!(dnums(&dict, b"BBox"), vec![0.0, 0.0, 24.0, 24.0]);
    let moved_note = dictionary! {
        "Subtype" => "Text",
        "Rect" => nums(&[10.0, 20.0, 34.0, 44.0]),
        "C" => nums(&[0.0, 0.0, 0.0]),
    };
    let (body, dict) = appearance_of(&moved_note);
    assert_eq!(body, "0 0 0 rg 0 0 0 RG 1 w 0.5 0.5 23 23 re b\n");
    assert_eq!(dnums(&dict, b"BBox"), vec![0.0, 0.0, 24.0, 24.0]);

    let ink = dictionary! {
        "Subtype" => "Ink",
        "Rect" => nums(&[0.0, 0.0, 100.0, 100.0]),
        "C" => nums(&[0.0, 0.0, 0.0]),
        "BS" => dictionary! { "W" => 2.0 },
        "InkList" => vec![Object::Array(nums(&[10.0, 20.0, 30.0, 40.0]))],
    };
    assert_eq!(
        appearance_of(&ink).0,
        "0 0 0 RG 2 w 1 J 1 j\n10 20 m\n30 40 l\nS\n"
    );

    let line = dictionary! {
        "Subtype" => "Line",
        "Rect" => nums(&[10.0, 20.0, 30.0, 40.0]),
        "C" => nums(&[0.0, 0.0, 0.0]),
        "BS" => dictionary! { "W" => 2.0 },
        "L" => nums(&[10.0, 20.0, 30.0, 40.0]),
    };
    assert_eq!(
        appearance_of(&line).0,
        "0 0 0 RG 2 w 1 J 10 20 m 30 40 l S\n"
    );

    let free = dictionary! {
        "Subtype" => "FreeText",
        "Rect" => nums(&[0.0, 0.0, 100.0, 50.0]),
        "C" => nums(&[0.0, 0.0, 0.0]),
        "Contents" => Object::string_literal("ab"),
        "DA" => Object::string_literal("/Helv 10 Tf 0 0 0 rg"),
    };
    assert_eq!(
        appearance_of(&free).0,
        "BT /Helv 10 Tf 0 0 0 rg 12 TL 2 38 Td\n(ab) Tj T*\nET"
    );
    let mut bordered = free.clone();
    bordered.set(
        "DA",
        Object::string_literal("/Helv 10 Tf 0 0 0 rg 0 0 1 RG"),
    );
    assert!(appearance_of(&bordered)
        .0
        .starts_with("0 0 1 RG 1 w 0.5 0.5 99 49 re S\nBT /Helv 10 Tf 0 0 0 rg 12 TL 2 38 Td\n"));
}

#[test]
fn arrow_line_box_grows_by_its_head_reach() {
    let plain = add(
        &fixture(),
        1,
        &Shape::Line([[60.0, 300.0], [200.0, 340.0]], false),
        [0.0; 4],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let arrow = add(
        &fixture(),
        1,
        &Shape::Line([[60.0, 300.0], [200.0, 340.0]], true),
        [0.0; 4],
        [200, 0, 0],
        2.0,
        1.0,
        "",
    )
    .unwrap();
    let p = dnums(&last_annot(&plain, 1).0, b"Rect");
    let a = dnums(&last_annot(&arrow, 1).0, b"Rect");
    let reach = 6.0 + 3.0 * 2.0;
    assert_near(
        &a,
        &[p[0] - reach, p[1] - reach, p[2] + reach, p[3] + reach],
    );
}

#[test]
fn point_must_lie_inside_the_rect_on_both_axes() {
    let bytes = highlight_page();
    let (u, v) = display_of(&bytes, 1, 150.0, 600.0);
    assert!(remove_at(&bytes, 1, u, v).unwrap().is_none());
    let (u, v) = display_of(&bytes, 1, 50.0, 510.0);
    assert!(remove_at(&bytes, 1, u, v).unwrap().is_none());
    let (u, v) = display_of(&bytes, 1, 150.0, 510.0);
    assert!(remove_at(&bytes, 1, u, v).unwrap().is_some());
}

#[test]
fn links_are_not_removed_by_a_click() {
    let link = dictionary! {
        "Type" => "Annot",
        "Subtype" => "Link",
        "Rect" => nums(&[100.0, 500.0, 200.0, 520.0]),
    };
    let bytes = with_raw_annot(&highlight_page(), 1, link);
    let (u, v) = display_of(&bytes, 1, 150.0, 510.0);
    let out = remove_at(&bytes, 1, u, v).unwrap().unwrap();
    assert_eq!(subtypes(&out, 1), ["Link"]);
}

/// REQ-ANN-100
#[test]
fn removal_keeps_popups_and_children_of_other_annotations() {
    let rect = [100.0, 500.0, 200.0, 520.0];
    let mut doc = Document::load_mem(&fixture()).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    let parent = doc.add_object(markup(b"Highlight", rect));
    let other = doc.add_object(markup(b"Highlight", [300.0, 500.0, 400.0, 520.0]));
    let own_popup = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Popup", "Parent" => parent,
        "Rect" => nums(&[210.0, 500.0, 300.0, 560.0]),
    });
    let foreign_popup = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Popup", "Parent" => other,
        "Rect" => nums(&[410.0, 500.0, 500.0, 560.0]),
    });
    let child = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Text", "Parent" => parent,
        "Rect" => nums(&[600.0, 600.0, 620.0, 620.0]),
    });
    doc.get_dictionary_mut(page_id).unwrap().set(
        "Annots",
        vec![
            parent.into(),
            foreign_popup.into(),
            child.into(),
            own_popup.into(),
        ],
    );
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    let (u, v) = display_center(&bytes, 1, rect);
    let out = remove_at(&bytes, 1, u, v).unwrap().unwrap();
    assert_eq!(subtypes(&out, 1), ["Popup", "Text"]);
}

#[test]
fn removal_keeps_an_indirect_annots_array_indirect() {
    let bytes = with_annots_at(
        &fixture(),
        1,
        vec![
            markup(b"Highlight", [100.0, 500.0, 200.0, 520.0]),
            markup(b"Highlight", [300.0, 500.0, 400.0, 520.0]),
        ],
        true,
    );
    let out = remove_index(&bytes, 1, 0).unwrap();
    let doc = Document::load_mem(&out).unwrap();
    let page_id = *doc.get_pages().get(&2).unwrap();
    assert!(matches!(
        doc.get_dictionary(page_id).unwrap().get(b"Annots"),
        Ok(Object::Reference(_))
    ));
    assert_eq!(subtypes(&out, 1), ["Highlight"]);
}

#[test]
fn new_annotation_is_appended_after_existing_annots() {
    for indirect in [false, true] {
        let bytes = with_annots_at(
            &fixture(),
            1,
            vec![markup(b"Highlight", [100.0, 500.0, 200.0, 520.0])],
            indirect,
        );
        let out = add(
            &bytes,
            1,
            &Shape::Rect,
            [60.0, 100.0, 120.0, 40.0],
            [200, 0, 0],
            2.0,
            0.5,
            "Ada",
        )
        .unwrap();
        assert_eq!(
            subtypes(&out, 1),
            ["Highlight", "Square"],
            "indirect {indirect}"
        );
    }
}

/// REQ-ANN-110
#[test]
fn moving_a_shape_replaces_its_appearance_stream() {
    let bytes = sample(&Shape::Rect, "Ada");
    let rect: [f32; 4] = dnums(&last_annot(&bytes, 1).0, b"Rect").try_into().unwrap();
    let (u, v) = display_center(&bytes, 1, rect);
    let moved = move_at(&bytes, 1, u, v, 5.0, 5.0).unwrap().unwrap();
    assert_eq!(form_count(&moved), form_count(&bytes));
}

/// REQ-ANN-70
#[test]
fn free_text_comment_edit_redraws_the_stream_at_the_box_size() {
    let bytes = sample(&Shape::FreeText("note".into()), "Ada");
    let index = list(&bytes).unwrap().last().unwrap().index;
    let out = set_contents(&bytes, 1, index, "other").unwrap();
    let (_, ap) = last_annot(&out, 1);
    assert!(ap.unwrap().contains("(other) Tj"));
    assert_near(
        &dnums(&last_ap_dict(&out, 1), b"BBox"),
        &[0.0, 0.0, 120.0, 40.0],
    );
}

/// REQ-ANN-230
#[test]
fn comment_adds_a_popup_only_to_notes_and_markup_with_text() {
    let markup_bytes = highlight_page();
    let index = list(&markup_bytes).unwrap().last().unwrap().index;
    let empty = set_contents(&markup_bytes, 1, index, "").unwrap();
    assert_eq!(subtypes(&empty, 1), ["Highlight"]);

    let square = sample(&Shape::Rect, "Ada");
    let index = list(&square).unwrap()[0].index;
    let commented = set_contents(&square, 1, index, "hi").unwrap();
    assert_eq!(subtypes(&commented, 1), ["Square"]);
    let (_, ap) = last_annot(&commented, 1);
    assert!(ap.unwrap().ends_with("re S\n"));

    let note = with_raw_annot(
        &fixture(),
        1,
        dictionary! {
            "Type" => "Annot",
            "Subtype" => "Text",
            "Rect" => nums(&[100.0, 500.0, 124.0, 524.0]),
            "Contents" => Object::string_literal(""),
        },
    );
    let index = list(&note).unwrap()[0].index;
    let commented = set_contents(&note, 1, index, "hi").unwrap();
    assert_eq!(subtypes(&commented, 1), ["Text", "Popup"]);
}

/// REQ-FRM-150
#[test]
fn arrow_resize_without_drag_keeps_the_head_reach_around_the_ends() {
    let bytes = with_raw_annot(
        &fixture(),
        1,
        dictionary! {
            "Type" => "Annot",
            "Subtype" => "Line",
            "Rect" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "L" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "BS" => dictionary! { "W" => 2.0 },
            "LE" => vec![Object::Name(b"None".to_vec()), Object::Name(b"OpenArrow".to_vec())],
            "C" => nums(&[0.0, 0.0, 0.0]),
            "CA" => 1.0,
            "F" => 4,
        },
    );
    let (u, v) = display_center(&bytes, 1, [100.0, 500.0, 200.0, 540.0]);
    let out = resize_at(&bytes, 1, u, v, 0.0, 0.0).unwrap().unwrap();
    assert_near(
        &dnums(&last_annot(&out, 1).0, b"Rect"),
        &[86.0, 486.0, 214.0, 554.0],
    );
}

/// REQ-FRM-150
#[test]
fn resize_needs_a_box_of_at_least_one_point_on_both_sides() {
    let square = |rect: [f32; 4]| {
        with_raw_annot(
            &fixture(),
            1,
            dictionary! {
                "Type" => "Annot",
                "Subtype" => "Square",
                "Rect" => nums(&rect),
                "C" => nums(&[0.0, 0.0, 0.0]),
                "CA" => 1.0,
                "F" => 4,
            },
        )
    };
    let thin = [100.0, 500.0, 101.0, 550.0];
    let (u, v) = display_center(&square(thin), 1, thin);
    let grown = resize_at(&square(thin), 1, u, v, 10.0, 0.0)
        .unwrap()
        .unwrap();
    let r = dnums(&last_annot(&grown, 1).0, b"Rect");
    assert_near(&[r[2] - r[0], r[3] - r[1]], &[11.0, 50.0]);

    let sliver = [100.0, 500.0, 100.5, 550.0];
    let (u, v) = display_center(&square(sliver), 1, sliver);
    let same = resize_at(&square(sliver), 1, u, v, 10.0, 0.0)
        .unwrap()
        .unwrap();
    assert_near(&dnums(&last_annot(&same, 1).0, b"Rect"), &sliver);

    let flat = [100.0, 500.0, 150.0, 501.0];
    let (u, v) = display_center(&square(flat), 1, flat);
    let taller = resize_at(&square(flat), 1, u, v, 0.0, 10.0)
        .unwrap()
        .unwrap();
    let r = dnums(&last_annot(&taller, 1).0, b"Rect");
    assert_near(&[r[2] - r[0], r[3] - r[1]], &[50.0, 11.0]);
}

/// REQ-FRM-150
#[test]
fn resize_without_drag_leaves_a_plain_line_unchanged() {
    let bytes = with_raw_annot(
        &fixture(),
        1,
        dictionary! {
            "Type" => "Annot",
            "Subtype" => "Line",
            "Rect" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "L" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "BS" => dictionary! { "W" => 2.0 },
            "C" => nums(&[0.0, 0.0, 0.0]),
            "CA" => 1.0,
            "F" => 4,
        },
    );
    let (u, v) = display_center(&bytes, 1, [100.0, 500.0, 200.0, 540.0]);
    let out = resize_at(&bytes, 1, u, v, 0.0, 0.0).unwrap().unwrap();
    assert_near(
        &dnums(&last_annot(&out, 1).0, b"Rect"),
        &[100.0, 500.0, 200.0, 540.0],
    );
}

/// REQ-FRM-150
#[test]
fn stamp_resize_keeps_the_aspect_of_the_dominant_drag() {
    let base = [100.0, 500.0, 150.0, 550.0];
    let size_after = |du: f32, dv: f32| {
        let bytes = with_raw_annot(
            &fixture(),
            1,
            dictionary! { "Type" => "Annot", "Subtype" => "Stamp", "Rect" => nums(&base), "F" => 4 },
        );
        let (u, v) = display_center(&bytes, 1, base);
        let out = resize_at(&bytes, 1, u, v, du, dv).unwrap().unwrap();
        let r = dnums(&last_annot(&out, 1).0, b"Rect");
        vec![r[2] - r[0], r[3] - r[1]]
    };
    assert_near(&size_after(10.0, 0.0), &[60.0, 60.0]);
    assert_near(&size_after(0.0, 20.0), &[70.0, 70.0]);
    assert_near(&size_after(12.5, -12.5), &[62.5, 62.5]);
    assert_near(&size_after(-1000.0, 0.0), &[5.0, 5.0]);
}

/// REQ-FRM-100
#[test]
fn restyle_writes_free_text_style_only_on_free_text() {
    let square = sample(&Shape::Rect, "Ada");
    let rect: [f32; 4] = dnums(&last_annot(&square, 1).0, b"Rect")
        .try_into()
        .unwrap();
    let (u, v) = display_center(&square, 1, rect);
    let out = restyle_at(
        &square,
        1,
        u,
        v,
        Some([0, 0, 255]),
        None,
        2.0,
        1.0,
        Some(20.0),
        None,
    )
    .unwrap()
    .unwrap();
    assert!(last_annot(&out, 1).0.get(b"DA").is_err());
}

/// REQ-FRM-100
#[test]
fn restyle_width_grows_the_box_by_the_stroke_and_head_reach() {
    let arrow = with_raw_annot(
        &fixture(),
        1,
        dictionary! {
            "Type" => "Annot",
            "Subtype" => "Line",
            "Rect" => nums(&[86.0, 486.0, 214.0, 554.0]),
            "L" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "BS" => dictionary! { "W" => 2.0 },
            "LE" => vec![Object::Name(b"None".to_vec()), Object::Name(b"OpenArrow".to_vec())],
            "C" => nums(&[0.0, 0.0, 0.0]),
            "CA" => 1.0,
            "F" => 4,
        },
    );
    let (u, v) = display_center(&arrow, 1, [86.0, 486.0, 214.0, 554.0]);
    let out = restyle_at(&arrow, 1, u, v, None, None, 4.0, 1.0, None, None)
        .unwrap()
        .unwrap();
    assert_near(
        &dnums(&last_annot(&out, 1).0, b"Rect"),
        &[78.0, 478.0, 222.0, 562.0],
    );

    let plain = with_raw_annot(
        &fixture(),
        1,
        dictionary! {
            "Type" => "Annot",
            "Subtype" => "Line",
            "Rect" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "L" => nums(&[100.0, 500.0, 200.0, 540.0]),
            "BS" => dictionary! { "W" => 2.0 },
            "C" => nums(&[0.0, 0.0, 0.0]),
            "CA" => 1.0,
            "F" => 4,
        },
    );
    let (u, v) = display_center(&plain, 1, [100.0, 500.0, 200.0, 540.0]);
    let out = restyle_at(&plain, 1, u, v, None, None, 4.0, 1.0, None, None)
        .unwrap()
        .unwrap();
    assert_near(
        &dnums(&last_annot(&out, 1).0, b"Rect"),
        &[98.0, 498.0, 202.0, 542.0],
    );
}

/// REQ-ANN-110
#[test]
fn pdf_date_handles_month_ends_leap_centuries_and_2038() {
    let at = |secs: u64| pdf_date(UNIX_EPOCH + std::time::Duration::from_secs(secs));
    assert_eq!(at(946_684_799), "D:19991231235959Z");
    assert_eq!(at(946_684_800), "D:20000101000000Z");
    assert_eq!(at(951_782_400), "D:20000229000000Z");
    assert_eq!(at(951_868_800), "D:20000301000000Z");
    assert_eq!(at(978_307_199), "D:20001231235959Z");
    assert_eq!(at(4_107_542_400), "D:21000301000000Z");
    assert_eq!(at(2_147_483_648), "D:20380119031408Z");
}

#[test]
fn jpeg_header_gives_size_and_color_space() {
    let rgb = jpeg(&jpeg_bytes(300, 200, 3)).unwrap();
    assert_eq!((rgb.width, rgb.height), (300, 200));
    assert_eq!(
        rgb.dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
        b"DeviceRGB"
    );
    let gray = jpeg(&jpeg_bytes(7, 9, 1)).unwrap();
    assert_eq!((gray.width, gray.height), (7, 9));
    assert_eq!(
        gray.dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
        b"DeviceGray"
    );
    assert!(jpeg(&jpeg_bytes(7, 9, 4)).is_err());

    let mut progressive = jpeg_bytes(7, 9, 3);
    progressive[3] = 0xC2;
    assert_eq!(jpeg(&progressive).unwrap().width, 7);

    let mut with_app0 = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00];
    with_app0.extend_from_slice(&jpeg_bytes(300, 200, 3)[2..]);
    let skipped = jpeg(&with_app0).unwrap();
    assert_eq!((skipped.width, skipped.height), (300, 200));

    let mut with_long_segment = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00];
    with_long_segment.extend_from_slice(&[0xFF, 0xE1, 0x01, 0x02]);
    with_long_segment.extend(std::iter::repeat_n(0u8, 256));
    with_long_segment.extend_from_slice(&jpeg_bytes(200, 300, 3)[2..]);
    let long = jpeg(&with_long_segment).unwrap();
    assert_eq!((long.width, long.height), (200, 300));

    let mut no_marker = jpeg_bytes(7, 9, 3);
    no_marker[2] = 0x00;
    assert!(jpeg(&no_marker).is_err());

    let truncated = [
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x0A, 0x00, 0x0A,
    ];
    assert!(jpeg(&truncated).is_err());
}

#[test]
fn png_is_decoded_to_eight_bit_rgb_with_alpha_only_when_translucent() {
    let sixteen = png_bytes(
        1,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Sixteen,
        &[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc],
    );
    let img = decode_png(&sixteen).unwrap();
    assert_eq!(img.data, vec![0x12, 0x56, 0x9a]);
    assert!(img.alpha.is_none());

    let opaque = png_bytes(
        1,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[1, 2, 3, 255],
    );
    assert!(decode_png(&opaque).unwrap().alpha.is_none());

    let translucent = png_bytes(
        2,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[1, 2, 3, 128, 4, 5, 6, 255],
    );
    let img = decode_png(&translucent).unwrap();
    assert_eq!(img.data, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(img.alpha, Some(vec![128, 255]));

    let gray = png_bytes(
        2,
        1,
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        &[10, 255, 20, 128],
    );
    let img = decode_png(&gray).unwrap();
    assert_eq!(img.data, vec![10, 10, 10, 20, 20, 20]);
    assert_eq!(img.alpha, Some(vec![255, 128]));
}

/// REQ-FRM-170
#[test]
fn stamp_image_is_fitted_into_the_rect_at_its_aspect_ratio() {
    let wide = png_bytes(4, 2, png::ColorType::Rgb, png::BitDepth::Eight, &[0; 24]);
    let bbox = |rect: [f32; 4]| {
        let bytes = add_image(&fixture(), 1, rect, &wide, "Ada").unwrap();
        dnums(&last_ap_dict(&bytes, 1), b"BBox")
    };
    assert_near(&bbox([10.0, 10.0, 100.0, 100.0]), &[0.0, 0.0, 100.0, 50.0]);
    assert_near(&bbox([10.0, 10.0, 200.0, 50.0]), &[0.0, 0.0, 100.0, 50.0]);
    assert_near(&bbox([10.0, 10.0, 2.0, 2.0]), &[0.0, 0.0, 8.0, 4.0]);
}

#[test]
fn image_size_must_be_within_the_limit() {
    let rect = [10.0, 10.0, 50.0, 50.0];
    let too_wide = png_bytes(
        4097,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &vec![0; 4097 * 3],
    );
    let too_tall = png_bytes(
        1,
        4097,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &vec![0; 4097 * 3],
    );
    let at_limit = png_bytes(
        4096,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &vec![0; 4096 * 3],
    );
    assert!(add_image(&fixture(), 1, rect, &too_wide, "").is_err());
    assert!(add_image(&fixture(), 1, rect, &too_tall, "").is_err());
    assert!(add_image(&fixture(), 1, rect, &at_limit, "").is_ok());
    let tall_at_limit = png_bytes(
        1,
        4096,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        &vec![0; 4096 * 3],
    );
    assert!(add_image(&fixture(), 1, rect, &tall_at_limit, "").is_ok());
    assert!(add_image(&fixture(), 1, rect, &jpeg_bytes(0, 10, 3), "").is_err());
}

/// REQ-SIG-110
#[test]
fn embedded_image_keeps_resources_and_names_its_form_uniquely() {
    for indirect in [false, true] {
        let mut doc = Document::load_mem(&fixture()).unwrap();
        let page_id = *doc.get_pages().get(&2).unwrap();
        let existing = dictionary! { "AnnowltateSig0" => Object::Null };
        let xobjects = if indirect {
            Object::Reference(doc.add_object(existing))
        } else {
            Object::Dictionary(existing)
        };
        doc.get_dictionary_mut(page_id).unwrap().set(
            "Resources",
            dictionary! { "Font" => dictionary! { "F9" => Object::Null }, "XObject" => xobjects },
        );
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let png = png_bytes(1, 1, png::ColorType::Rgb, png::BitDepth::Eight, &[1, 2, 3]);
        let out = embed_image(&bytes, 1, [10.0, 10.0, 50.0, 50.0], &png).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let page_id = *doc.get_pages().get(&2).unwrap();
        let resources = page_resources(&doc, page_id).unwrap();
        assert!(resources.has(b"Font"), "indirect {indirect}");
        let xo = doc
            .dereference(resources.get(b"XObject").unwrap())
            .unwrap()
            .1
            .as_dict()
            .unwrap();
        assert!(
            xo.has(b"AnnowltateSig0") && xo.has(b"AnnowltateSig1"),
            "indirect {indirect}"
        );
    }
}

/// REQ-SIG-110
#[test]
fn embedded_image_is_drawn_after_every_existing_content_stream() {
    for single in [false, true] {
        let mut doc = Document::load_mem(&fixture()).unwrap();
        let page_id = *doc.get_pages().get(&2).unwrap();
        let a = doc.add_object(Stream::new(Dictionary::new(), b"BT ET".to_vec()));
        let b = doc.add_object(Stream::new(Dictionary::new(), b"BT ET".to_vec()));
        let contents = if single {
            Object::Reference(a)
        } else {
            Object::Array(vec![a.into(), b.into()])
        };
        doc.get_dictionary_mut(page_id)
            .unwrap()
            .set("Contents", contents);
        let before = page_contents(&doc, doc.get_dictionary(page_id).unwrap()).len();
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let png = png_bytes(1, 1, png::ColorType::Rgb, png::BitDepth::Eight, &[1, 2, 3]);
        let out = embed_image(&bytes, 1, [10.0, 10.0, 50.0, 50.0], &png).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let page_id = *doc.get_pages().get(&2).unwrap();
        let after = page_contents(&doc, doc.get_dictionary(page_id).unwrap()).len();
        assert_eq!(after, before + 2, "single {single}");
    }
}
