use annowltate_domain::{DocId, PdfEngine};
use annowltate_pdf::{remove_under_marks, sanitize, PdfiumEngine};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

const MARK: [f32; 4] = [10.0, 10.0, 180.0, 40.0];
const MARK_TLBR: [f32; 4] = [10.0, 10.0, 190.0, 50.0];
const KEEP_TLBR: [f32; 4] = [0.0, 55.0, 200.0, 100.0];
const RIGHT: [f32; 4] = [100.0, 10.0, 95.0, 40.0];
const PAGE_TLBR: [f32; 4] = [0.0, 0.0, 200.0, 100.0];
const BLACK: [u8; 3] = [0, 0, 0];
const SECRET: &str = "SECRET-4711";

fn engine() -> PdfiumEngine {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap()
}

fn page_content(bytes: &[u8]) -> String {
    let doc = Document::load_mem(bytes).unwrap();
    let page = doc.get_pages()[&1];
    String::from_utf8_lossy(&doc.get_page_content(page)).into_owned()
}

fn needles() -> Vec<Vec<u8>> {
    let hex: String = SECRET.bytes().map(|b| format!("{b:02X}")).collect();
    let utf16: Vec<u8> = SECRET.encode_utf16().flat_map(u16::to_be_bytes).collect();
    vec![SECRET.as_bytes().to_vec(), hex.into_bytes(), utf16]
}

fn leaks(bytes: &[u8]) -> bool {
    let mut doc = Document::load_mem(bytes).unwrap();
    doc.decompress();
    let mut raw = Vec::new();
    doc.save_to(&mut raw).unwrap();
    needles()
        .iter()
        .any(|n| raw.windows(n.len()).any(|w| w == n.as_slice()))
}

fn page_pdf(content: &str, widths: bool) -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    let mut font = dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    };
    if widths {
        font.set("FirstChar", 32);
        font.set("LastChar", 126);
        font.set("Widths", vec![556.into(); 95]);
    }
    let font = doc.add_object(font);
    let image = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        },
        vec![0u8],
    ));
    let contents = doc.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
    let pages = doc.new_object_id();
    let page = doc.new_object_id();
    let catalog = dictionary! { "Type" => "Catalog", "Pages" => pages };
    let page_dict = dictionary! {
        "Type" => "Page", "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
        "Contents" => contents,
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font },
            "XObject" => dictionary! { "Im0" => image },
        },
    };
    doc.objects.insert(page, page_dict.into());
    doc.objects.insert(
        pages,
        dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }.into(),
    );
    let catalog = doc.add_object(catalog);
    doc.trailer.set("Root", catalog);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn edited(content: &str, edit: impl FnOnce(&mut Document, ObjectId)) -> Vec<u8> {
    let mut doc = Document::load_mem(&page_pdf(content, true)).unwrap();
    let page = doc.get_pages()[&1];
    edit(&mut doc, page);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn with_form(form: &str, bbox: [i64; 4], own_resources: bool) -> Vec<u8> {
    edited("q 1 0 0 1 0 0 cm /Fm0 Do Q", |doc, page| {
        let res = doc.get_dictionary(page).unwrap().get(b"Resources").unwrap();
        let font = res.as_dict().unwrap().get(b"Font").unwrap().clone();
        let mut dict = dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => bbox.map(Object::from).to_vec(),
        };
        if own_resources {
            dict.set("Resources", dictionary! { "Font" => font });
        }
        let form = doc.add_object(Stream::new(dict, form.as_bytes().to_vec()));
        let page = doc.get_dictionary_mut(page).unwrap();
        let res = page.get_mut(b"Resources").unwrap().as_dict_mut().unwrap();
        let xobjects = res.get_mut(b"XObject").unwrap().as_dict_mut().unwrap();
        xobjects.set("Fm0", form);
    })
}

fn boxed(content: &str, key: &str, rect: [i64; 4]) -> Vec<u8> {
    edited(content, |doc, page| {
        doc.get_dictionary_mut(page)
            .unwrap()
            .set(key, rect.map(Object::from).to_vec());
    })
}

fn font_edited(content: &str, edit: impl FnOnce(&mut Dictionary)) -> Vec<u8> {
    edited(content, |doc, page| {
        let res = doc.get_dictionary(page).unwrap().get(b"Resources").unwrap();
        let fonts = res
            .as_dict()
            .unwrap()
            .get(b"Font")
            .unwrap()
            .as_dict()
            .unwrap();
        let id = fonts.get(b"F1").unwrap().as_reference().unwrap();
        edit(doc.get_dictionary_mut(id).unwrap());
    })
}

fn text(bytes: &[u8], tlbr: [f32; 4]) -> String {
    let e = engine();
    e.open(DocId(82), 1, "t", bytes.to_vec().into()).unwrap();
    e.text_in(DocId(82), 0, tlbr).unwrap()
}

fn assert_redacted(src: &[u8], mark: [f32; 4], tlbr: [f32; 4]) -> Vec<u8> {
    assert!(leaks(src), "fixture must contain the secret");
    let out = remove_under_marks(src, 0, &[mark], BLACK)
        .unwrap()
        .expect("exact removal");
    assert!(!leaks(&out));
    let left = text(&out, tlbr);
    assert!(left.trim().is_empty(), "{left:?} {}", page_content(&out));
    out
}

/// REQ-PGE-250: glyphs under a mark leave the saved bytes and the pdfium text; other glyphs stay.
#[test]
fn exact_removal_drops_glyphs_under_the_mark() {
    let src = page_pdf(
        &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj 0 -40 Td (keep me) Tj ET"),
        true,
    );
    let out = remove_under_marks(&src, 0, &[MARK], BLACK)
        .unwrap()
        .expect("exact removal");
    assert!(leaks(&src), "fixture must contain the secret");
    assert!(!leaks(&out));
    let e = engine();
    e.open(DocId(80), 1, "t", out.clone().into()).unwrap();
    assert!(e
        .text_in(DocId(80), 0, MARK_TLBR)
        .unwrap()
        .trim()
        .is_empty());
    assert!(e.text_in(DocId(80), 0, KEEP_TLBR).unwrap().contains("keep"));
}

/// REQ-PGE-280: a mark is painted with the fill color, so a red fill renders red under the mark.
#[test]
fn exact_removal_paints_marks_with_the_fill_color() {
    let src = page_pdf(&format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"), true);
    let out = remove_under_marks(&src, 0, &[MARK], [255, 0, 0])
        .unwrap()
        .expect("exact removal");
    let e = engine();
    e.open(DocId(86), 1, "t", out.into()).unwrap();
    let page = e.render(DocId(86), 0, 1.0).unwrap();
    let i = ((30 * page.width + 100) * 4) as usize;
    assert!(page.rgba[i] > 200 && page.rgba[i + 1] < 32 && page.rgba[i + 2] < 32);
}

/// REQ-PGE-250: a form XObject whose box overlaps a mark but whose content lies outside it is kept.
#[test]
fn form_content_outside_the_mark_is_kept() {
    let src = with_form(
        "BT /F1 24 Tf 20 20 Td (keep me) Tj ET",
        [0, 0, 200, 100],
        true,
    );
    let out = remove_under_marks(&src, 0, &[MARK], BLACK)
        .unwrap()
        .expect("exact removal");
    assert!(text(&out, KEEP_TLBR).contains("keep"));
}

/// REQ-PGE-250: lines placed by TL, TD, T*, ' and " are tracked, so the secret goes and the last line stays.
#[test]
fn exact_removal_follows_line_operators() {
    let src = page_pdf(
        &format!(
            "BT /F1 8 Tf 10 TL 20 84 Td ({SECRET}) Tj ({SECRET}) ' 0 -12 TD ({SECRET}) Tj \
             1 0 ({SECRET}) \" 26 TL (keep me) ' ET"
        ),
        true,
    );
    let out = assert_redacted(&src, MARK, MARK_TLBR);
    assert!(text(&out, KEEP_TLBR).contains("keep me"));
}

/// REQ-PGE-250: a rotated text matrix moves the glyph boxes with it.
#[test]
fn exact_removal_follows_rotated_text_matrix() {
    let src = page_pdf(
        &format!(
            "BT /F1 8 Tf 0.866 0.5 -0.5 0.866 20 55 Tm ({SECRET}) Tj \
             0 -1 1 0 20 38 Tm (keep me) Tj ET"
        ),
        true,
    );
    let out = assert_redacted(&src, MARK, MARK_TLBR);
    assert!(page_content(&out).contains("(keep me) Tj"));
}

/// REQ-PGE-250: nested cm operators compose in order, and Q restores the matrix.
#[test]
fn exact_removal_follows_scaled_ctm() {
    let src = page_pdf(
        &format!(
            "1 0 0 1 0 40 cm q 2 0 0 2 0 0 cm BT /F1 6 Tf 10 10 Td ({SECRET}) Tj ET Q \
             q 0.5 0 0 0.5 0 0 cm BT /F1 24 Tf 40 -40 Td (keep me) Tj ET Q"
        ),
        true,
    );
    let out = assert_redacted(&src, MARK, MARK_TLBR);
    assert!(text(&out, KEEP_TLBR).contains("keep me"));
}

/// REQ-PGE-250: TJ offsets move by 1/1000 em times the horizontal scaling.
#[test]
fn exact_removal_follows_tj_kerning_and_scaling() {
    let src = page_pdf(
        &format!("BT /F1 10 Tf 50 Tz 5 60 Td [(keep) -26000 ({SECRET}) 20000 (tail)] TJ ET"),
        true,
    );
    let out = assert_redacted(&src, RIGHT, RIGHT);
    let content = page_content(&out);
    assert!(
        content.contains("(keep)") && content.contains("(tail)"),
        "{content}"
    );
}

/// REQ-PGE-250: a secret split over several Tj operators and moved by word spacing is removed.
#[test]
fn exact_removal_follows_text_split_across_operators() {
    let src = page_pdf(
        "BT /F1 10 Tf 5 60 Td 80 Tw (keep ) Tj (SEC) Tj (RET-4) Tj (711) Tj ET",
        true,
    );
    assert!(text(&src, RIGHT).contains("SECRET-4711"));
    let out = remove_under_marks(&src, 0, &[RIGHT], BLACK)
        .unwrap()
        .expect("exact removal");
    let all = text(&out, PAGE_TLBR);
    assert!(all.contains("keep"), "{all}");
    for part in ["SEC", "RET", "711"] {
        assert!(!all.contains(part), "{all}");
        assert!(!page_content(&out).contains(part));
    }
}

/// REQ-PGE-250, REQ-PGE-290: a page with several content streams becomes one stream without the secret.
#[test]
fn exact_removal_handles_split_content_streams() {
    let src = edited("", |doc, page| {
        let a = doc.add_object(Stream::new(dictionary! {}, b"BT /F1 24 Tf".to_vec()));
        let b = doc.add_object(Stream::new(
            dictionary! {},
            format!("20 60 Td ({SECRET}) Tj 0 -40 Td (keep me) Tj ET").into_bytes(),
        ));
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Contents", vec![a.into(), b.into()]);
    });
    let out = assert_redacted(&src, MARK, MARK_TLBR);
    assert!(text(&out, KEEP_TLBR).contains("keep me"));
}

/// REQ-PGE-250: marks map through a MediaBox whose origin is not zero.
#[test]
fn exact_removal_follows_shifted_media_box() {
    let src = boxed(
        &format!("BT /F1 24 Tf -30 160 Td ({SECRET}) Tj 0 -40 Td (keep me) Tj ET"),
        "MediaBox",
        [-50, 100, 150, 200],
    );
    let out = assert_redacted(&src, MARK, MARK_TLBR);
    let all = text(&out, [-1e4, -1e4, 2e4, 2e4]);
    assert!(all.contains("keep me") && !all.contains("SEC"), "{all}");
}

/// REQ-PGE-250: marks map through the CropBox clipped to the MediaBox, as pdfium displays the page.
#[test]
fn exact_removal_follows_crop_box_clipped_to_media_box() {
    let inside = boxed(
        &format!("BT /F1 24 Tf 70 110 Td ({SECRET}) Tj ET"),
        "MediaBox",
        [0, 0, 300, 200],
    );
    let mut doc = Document::load_mem(&inside).unwrap();
    let page = doc.get_pages()[&1];
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("CropBox", [50, 50, 250, 150].map(Object::from).to_vec());
    let mut cropped = Vec::new();
    doc.save_to(&mut cropped).unwrap();
    assert_redacted(&cropped, MARK, MARK_TLBR);
    let overhang = boxed(
        &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"),
        "CropBox",
        [0, 0, 200, 150],
    );
    assert_redacted(&overhang, MARK, MARK_TLBR);
}

/// REQ-PGE-250, REQ-PGE-310: removed glyphs inside marked content with a replacement text fall back to raster,
/// because the replacement text would keep the secret.
#[test]
fn marked_content_with_replacement_text_falls_back_to_raster() {
    let show = format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET EMC");
    for props in [
        format!("<< /ActualText ({SECRET}) >>"),
        format!("<< /Alt ({SECRET}) >>"),
        "/P0".to_owned(),
        "/Missing".to_owned(),
    ] {
        let src = edited(&format!("/Span {props} BDC {show}"), |doc, page| {
            let page = doc.get_dictionary_mut(page).unwrap();
            let res = page.get_mut(b"Resources").unwrap().as_dict_mut().unwrap();
            res.set(
                "Properties",
                dictionary! { "P0" => dictionary! { "ActualText" => Object::string_literal(SECRET) } },
            );
        });
        assert!(
            remove_under_marks(&src, 0, &[MARK], BLACK)
                .unwrap()
                .is_none(),
            "{props}"
        );
    }
    let plain = page_pdf(
        &format!("/Span << /MCID 0 >> BDC {show} /Tag BMC EMC"),
        true,
    );
    assert_redacted(&plain, MARK, MARK_TLBR);
}

/// REQ-PGE-310: a glyph without a known width falls back to raster, because later glyph positions are unknown.
#[test]
fn glyph_without_width_falls_back_to_raster() {
    let shown = format!("BT /F1 24 Tf 20 60 Td (\\310{SECRET}) Tj ET");
    let outside = page_pdf(&shown, true);
    assert!(remove_under_marks(&outside, 0, &[MARK], BLACK)
        .unwrap()
        .is_none());
    let short = font_edited(&shown.replace("\\310", ""), |f| f.set("LastChar", 64));
    assert!(remove_under_marks(&short, 0, &[MARK], BLACK)
        .unwrap()
        .is_none());
    let missing = font_edited(&shown, |f| {
        f.set("LastChar", 64);
        f.set(
            "FontDescriptor",
            dictionary! { "Type" => "FontDescriptor", "FontName" => "Helvetica", "MissingWidth" => 556 },
        );
    });
    assert_redacted(&missing, MARK, MARK_TLBR);
}

/// REQ-PGE-280: the mark is painted in page space, whatever matrix, clip or text object the page leaves open.
#[test]
fn mark_paint_ignores_state_left_open_by_the_page() {
    let src = page_pdf(
        &format!("Q q 0.5 0 0 0.5 0 0 cm 0 0 60 60 re W n BT /F1 48 Tf 40 120 Td ({SECRET}) Tj"),
        true,
    );
    let out = remove_under_marks(&src, 0, &[MARK], BLACK)
        .unwrap()
        .expect("exact removal");
    assert!(!leaks(&out));
    let e = engine();
    e.open(DocId(83), 1, "t", out.into()).unwrap();
    let page = e.render(DocId(83), 0, 1.0).unwrap();
    for (x, y) in [(12, 12), (185, 13), (100, 45)] {
        let i = ((y * page.width + x) * 4) as usize;
        assert!(page.rgba[i..i + 3].iter().all(|&c| c < 32), "{x},{y}");
    }
}

/// REQ-PGE-300: sanitize removes document info, XMP, scripts, and embedded files.
#[test]
fn sanitize_removes_metadata_scripts_and_attachments() {
    let base = page_pdf("BT /F1 24 Tf 20 20 Td (keep me) Tj ET", true);
    let mut doc = Document::load_mem(&base).unwrap();
    let info = doc.add_object(dictionary! { "Title" => Object::string_literal(SECRET) });
    doc.trailer.set("Info", info);
    let meta = doc.add_object(Stream::new(
        dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
        SECRET.as_bytes().to_vec(),
    ));
    let script = doc.add_object(dictionary! {
        "S" => "JavaScript", "JS" => Object::string_literal(SECRET),
    });
    let file =
        doc.add_object(dictionary! { "Type" => "Filespec", "F" => Object::string_literal(SECRET) });
    let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    let catalog = doc.get_dictionary_mut(root).unwrap();
    catalog.set("Metadata", meta);
    catalog.set("OpenAction", script);
    catalog.set(
        "Names",
        dictionary! {
            "JavaScript" => dictionary! { "Names" => vec![Object::string_literal("a"), script.into()] },
            "EmbeddedFiles" => dictionary! { "Names" => vec![Object::string_literal("a"), file.into()] },
        },
    );
    let mut src = Vec::new();
    doc.save_to(&mut src).unwrap();
    assert!(leaks(&src), "fixture must contain the secret");
    let out = sanitize(&src).unwrap();
    assert!(!leaks(&out));
    let e = engine();
    e.open(DocId(81), 1, "s", out.clone().into()).unwrap();
    assert!(e.text_in(DocId(81), 0, KEEP_TLBR).unwrap().contains("keep"));
}
