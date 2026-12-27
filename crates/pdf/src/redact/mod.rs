mod font;
mod raster;
mod sanitize;
mod walker;

pub use raster::{burn, flatten_page};
pub use sanitize::sanitize;

use crate::gc::purge;
use crate::util::{
    bad, dict_rect, inherited, load_editable, nums, page_annots, page_id, page_resources_chain,
    save_doc, MAX_CONTENT,
};
use annowltate_domain::Result;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use walker::Walker;

type Matrix = [f32; 6];
type Images = HashMap<Vec<u8>, (Dictionary, Vec<u8>)>;

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
const UNIT: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// REQ-PGE-250, REQ-PGE-260, REQ-PGE-270, REQ-PGE-290
/// Removes the glyphs, paths, images and annotations under `rects` from one page, keeping the rest.
/// `rects` are `[x, y, w, h]` in points from the top left of the crop box, as the page is displayed.
/// Returns `None` when some content under a mark cannot be removed exactly. The caller then
/// rasterizes the page with `burn` and `flatten_page`.
pub fn remove_under_marks(
    bytes: &[u8],
    page: u32,
    rects: &[[f32; 4]],
    fill: [u8; 3],
) -> Result<Option<Vec<u8>>> {
    let mut doc = load_editable(bytes)?;
    let pid = page_id(&doc, page)?;
    let Some(frame) = page_frame(&doc, pid) else {
        return Ok(None);
    };
    let marks: Vec<[f32; 4]> = rects.iter().map(|r| to_user(frame, *r)).collect();
    let Ok(bytes) = doc.get_page_content_with_limit(pid, MAX_CONTENT) else {
        return Ok(None);
    };
    let budget = Cell::new(MAX_CONTENT.saturating_sub(bytes.len()));
    let Ok(content) = Content::decode_strict(&bytes) else {
        return Ok(None);
    };
    let resources = page_resources_chain(&doc, pid);
    let walker = Walker::new(&doc, resources, &marks, fill, &budget);
    let Some((mut ops, images)) = walker.run(&content.operations) else {
        return Ok(None);
    };
    if !images.is_empty() {
        let mut res = merged_resources(&doc, pid);
        let mut xobjects = match res.get(b"XObject") {
            Ok(Object::Dictionary(d)) => d.clone(),
            _ => return Ok(None),
        };
        for (name, (mut dict, data)) in images {
            dict.remove(b"Filter");
            dict.remove(b"Length");
            let mut image = Stream::new(dict, data);
            let _ = image.compress();
            xobjects.set(name, doc.add_object(image));
        }
        res.set("XObject", xobjects);
        doc.get_dictionary_mut(pid)
            .map_err(bad)?
            .set("Resources", res);
    }
    ops.extend(paint(&marks, fill));
    drop_annots(&mut doc, pid, |d| {
        d.and_then(|d| dict_rect(d, b"Rect"))
            .is_none_or(|r| hits(r, &marks))
    })?;
    let mut stream = Stream::new(
        dictionary! {},
        Content { operations: ops }.encode().map_err(bad)?,
    );
    let _ = stream.compress();
    let contents = doc.add_object(stream);
    let page_dict = doc.get_dictionary_mut(pid).map_err(bad)?;
    page_dict.set("Contents", contents);
    page_dict.remove(b"Thumb");
    drop_structure(&mut doc)?;
    doc.prune_objects();
    Ok(Some(save_doc(doc)?))
}

fn mul(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn shift(x: f32, y: f32) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn bbox(m: Matrix, [x0, y0, x1, y1]: [f32; 4]) -> [f32; 4] {
    let pts = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
        .map(|(x, y)| (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]));
    let xs = pts.map(|p| p.0);
    let ys = pts.map(|p| p.1);
    [
        xs.into_iter().fold(f32::MAX, f32::min),
        ys.into_iter().fold(f32::MAX, f32::min),
        xs.into_iter().fold(f32::MIN, f32::max),
        ys.into_iter().fold(f32::MIN, f32::max),
    ]
}

fn invert([a, b, c, d, e, f]: Matrix) -> Option<Matrix> {
    let det = a * d - b * c;
    let inv = [
        d / det,
        -b / det,
        -c / det,
        a / det,
        (c * f - d * e) / det,
        (b * e - a * f) / det,
    ];
    (det.is_normal() && inv.iter().all(|v| v.is_finite())).then_some(inv)
}

fn span(lo: f32, hi: f32, size: usize) -> std::ops::Range<usize> {
    let scaled = |v: f32| v.clamp(0.0, 1.0) * size as f32;
    (scaled(lo).floor() as usize).min(size)..(scaled(hi).ceil() as usize).min(size)
}

fn union(a: Option<[f32; 4]>, b: [f32; 4]) -> Option<[f32; 4]> {
    Some(match a {
        None => b,
        Some(a) => [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ],
    })
}

fn hits(a: [f32; 4], marks: &[[f32; 4]]) -> bool {
    marks
        .iter()
        .any(|m| a[0] <= m[2] && m[0] <= a[2] && a[1] <= m[3] && m[1] <= a[3])
}

fn normalized(v: [f32; 4]) -> [f32; 4] {
    [
        v[0].min(v[2]),
        v[1].min(v[3]),
        v[0].max(v[2]),
        v[1].max(v[3]),
    ]
}

fn to_user(frame: [f32; 4], [x, y, w, h]: [f32; 4]) -> [f32; 4] {
    normalized([
        frame[0] + x,
        frame[3] - y - h,
        frame[0] + x + w,
        frame[3] - y,
    ])
}

fn merged_resources(doc: &Document, page: ObjectId) -> Dictionary {
    let mut res = Dictionary::new();
    for d in page_resources_chain(doc, page) {
        for (key, value) in d.iter() {
            let value = doc.dereference(value).map_or(value, |(_, o)| o);
            match (value, res.get_mut(key)) {
                (Object::Dictionary(src), Ok(Object::Dictionary(dst))) => {
                    for (name, o) in src.iter() {
                        if !dst.has(name) {
                            dst.set(name.clone(), o.clone());
                        }
                    }
                }
                (_, Err(_)) => res.set(key.clone(), value.clone()),
                _ => {}
            }
        }
    }
    res
}

fn page_frame(doc: &Document, page: ObjectId) -> Option<[f32; 4]> {
    let dict = doc.get_dictionary(page).ok()?;
    let rotate = inherited(doc, dict, b"Rotate").map_or(Some(0.0), |o| o.as_float().ok())?;
    if rotate.rem_euclid(360.0) != 0.0 {
        return None;
    }
    let rect = |key: &[u8]| {
        Some(normalized(nums::<4>(
            inherited(doc, dict, key)?.as_array().ok()?,
        )?))
    };
    let media = rect(b"MediaBox")?;
    let crop = rect(b"CropBox").unwrap_or(media);
    let frame = [
        media[0].max(crop[0]),
        media[1].max(crop[1]),
        media[2].min(crop[2]),
        media[3].min(crop[3]),
    ];
    (frame[0] < frame[2] && frame[1] < frame[3]).then_some(frame)
}

fn drop_annots(
    doc: &mut Document,
    page: ObjectId,
    doomed: impl Fn(Option<&Dictionary>) -> bool,
) -> Result<()> {
    let items = page_annots(doc, page);
    let count = items.len();
    let mut kept = Vec::new();
    let mut gone = Vec::new();
    for item in items {
        let drop = match &item {
            Object::Reference(id) => doomed(doc.get_dictionary(*id).ok()),
            Object::Dictionary(d) => doomed(Some(d)),
            _ => doomed(None),
        };
        match (drop, item) {
            (false, item) => kept.push(item),
            (true, Object::Reference(id)) => gone.push(id),
            (true, _) => {}
        }
    }
    if kept.len() == count {
        return Ok(());
    }
    doc.get_dictionary_mut(page)
        .map_err(bad)?
        .set("Annots", Object::Array(kept));
    unlink_annots(doc, &gone);
    Ok(())
}

fn paint(marks: &[[f32; 4]], fill: [u8; 3]) -> Vec<Operation> {
    let mut ops = vec![
        Operation::new("q", vec![]),
        Operation::new(
            "rg",
            fill.map(|c| Object::Real(f32::from(c) / 255.0)).to_vec(),
        ),
    ];
    for [x0, y0, x1, y1] in marks {
        ops.push(Operation::new(
            "re",
            vec![
                Object::Real(*x0),
                Object::Real(*y0),
                Object::Real(x1 - x0),
                Object::Real(y1 - y0),
            ],
        ));
        ops.push(Operation::new("f", vec![]));
    }
    ops.push(Operation::new("Q", vec![]));
    ops
}

fn fill_pixel(fill: [u8; 3], n: usize) -> Vec<u8> {
    let [r, g, b] = fill.map(|c| f32::from(c) / 255.0);
    let to_byte = |v: f32| (v * 255.0).round() as u8;
    match n {
        1 => vec![to_byte(0.299 * r + 0.587 * g + 0.114 * b)],
        4 => {
            let max = r.max(g).max(b);
            vec![
                to_byte(max - r),
                to_byte(max - g),
                to_byte(max - b),
                to_byte(1.0 - max),
            ]
        }
        _ => fill.to_vec(),
    }
}

fn unlink_annots(doc: &mut Document, annots: &[ObjectId]) {
    for &id in annots {
        let mut cur = id;
        for _ in 0..64 {
            let Ok(d) = doc.get_dictionary_mut(cur) else {
                break;
            };
            for key in [&b"V"[..], b"DV", b"RV"] {
                d.remove(key);
            }
            let Ok(parent) = d.get(b"Parent").and_then(Object::as_reference) else {
                break;
            };
            cur = parent;
        }
    }
    purge(doc, annots.iter().copied().collect(), &HashSet::new());
}

fn drop_structure(doc: &mut Document) -> Result<()> {
    let catalog = doc.catalog_mut().map_err(bad)?;
    catalog.remove(b"StructTreeRoot");
    catalog.remove(b"MarkInfo");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Object;

    const MARK: [f32; 4] = [10.0, 10.0, 180.0, 40.0];
    const BLACK: [u8; 3] = [0, 0, 0];
    const SECRET: &str = "SECRET-4711";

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

    fn raw_leaks(bytes: &[u8]) -> bool {
        needles()
            .iter()
            .any(|n| bytes.windows(n.len()).any(|w| w == n.as_slice()))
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

    /// One page, 200x100 points, Helvetica as F1, plus an image XObject as Im0. Content is not compressed.
    fn page_pdf(content: &str, widths: bool, widget: bool) -> Vec<u8> {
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
        let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages };
        let mut page_dict = dictionary! {
            "Type" => "Page", "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
            "Contents" => contents,
            "Resources" => dictionary! {
                "Font" => dictionary! { "F1" => font },
                "XObject" => dictionary! { "Im0" => image },
            },
        };
        if widget {
            let w = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal("f"),
                "V" => Object::string_literal(SECRET), "Rect" => vec![10.into(), 55.into(), 190.into(), 85.into()],
                "P" => page,
            });
            page_dict.set("Annots", vec![w.into()]);
            catalog.set("AcroForm", dictionary! { "Fields" => vec![w.into()] });
        }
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
        let mut doc = Document::load_mem(&page_pdf(content, true, false)).unwrap();
        let page = doc.get_pages()[&1];
        edit(&mut doc, page);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn with_resource(
        content: &str,
        category: &str,
        name: &str,
        make: impl FnOnce(&mut Document) -> Object,
    ) -> Vec<u8> {
        edited(content, |doc, page| {
            let id = make(doc);
            let page = doc.get_dictionary_mut(page).unwrap();
            let res = page.get_mut(b"Resources").unwrap().as_dict_mut().unwrap();
            res.set(category, dictionary! { name => id });
        })
    }

    fn rgb_image(width: i64, height: i64) -> Dictionary {
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => width, "Height" => height,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        }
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

    fn secret_form(subtype: &str) -> Dictionary {
        dictionary! {
            "Type" => subtype, "BBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
            "Subtype" => "Form", "PatternType" => 1, "PaintType" => 1, "TilingType" => 1,
            "XStep" => 200, "YStep" => 100,
        }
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

    fn boxed(content: &str, key: &str, rect: [i64; 4]) -> Vec<u8> {
        edited(content, |doc, page| {
            doc.get_dictionary_mut(page)
                .unwrap()
                .set(key, rect.map(Object::from).to_vec());
        })
    }

    fn helvetica() -> Dictionary {
        dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
            "FirstChar" => 32, "LastChar" => 126, "Widths" => vec![556.into(); 95],
        }
    }

    fn stream_bytes(bytes: &[u8]) -> Vec<Vec<u8>> {
        Document::load_mem(bytes)
            .unwrap()
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter_map(|s| s.get_plain_content().ok())
            .collect()
    }

    fn append_revision(base: &[u8], id: u32, body: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(base).into_owned();
        let prev: usize = text
            .rsplit("startxref")
            .next()
            .unwrap()
            .trim()
            .trim_end_matches("%%EOF")
            .trim()
            .parse()
            .unwrap();
        let doc = Document::load_mem(base).unwrap();
        let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        let size = (doc.max_id + 1).max(id + 1);
        let mut out = base.to_vec();
        out.push(b'\n');
        let offset = out.len();
        out.extend(format!("{id} 0 obj\n").as_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
        let xref = out.len();
        out.extend(
            format!(
                "xref\n{id} 1\n{offset:010} 00000 n \ntrailer\n<< /Size {size} /Root {} {} R /Prev {prev} >>\nstartxref\n{xref}\n%%EOF\n",
                root.0, root.1
            )
            .as_bytes(),
        );
        out
    }

    fn approx(got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-3, "{got:?} != {want:?}");
        }
    }

    /// REQ-PGE-260: a vector path that intersects a mark is removed and the mark is painted.
    #[test]
    fn exact_removal_drops_paths_under_the_mark() {
        let src = page_pdf(
            "0 0 1 rg 30 60 20 20 re f BT /F1 24 Tf 20 20 Td (keep) Tj ET",
            true,
            false,
        );
        let out = remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        let content = page_content(&out);
        assert!(!content.contains("30 60 20 20 re"), "{content}");
        assert!(content.contains("(keep) Tj"), "{content}");
    }

    /// REQ-PGE-260: a stroked path whose line width reaches into a mark is removed, also when an
    /// ExtGState sets the width or the matrix scales it; a thin stroke nearby stays.
    #[test]
    fn exact_removal_counts_the_stroke_width() {
        for content in [
            "20 w 1 j 30 45 m 80 45 l S",
            "q 10 0 0 10 0 0 cm 2 w 1 j 3 4.5 m 8 4.5 l S Q",
            "/GS0 gs 30 45 m 80 45 l S",
        ] {
            let src = with_resource(content, "ExtGState", "GS0", |_| {
                dictionary! { "Type" => "ExtGState", "LW" => 20, "LJ" => 1 }.into()
            });
            let out = remove_under_marks(&src, 0, &[MARK], BLACK)
                .unwrap()
                .expect("exact removal");
            let left = page_content(&out);
            assert!(!left.contains(" l"), "{content}: {left}");
        }
        let thin = page_pdf("30 40 m 80 40 l S", true, false);
        let out = remove_under_marks(&thin, 0, &[MARK], BLACK)
            .unwrap()
            .unwrap();
        assert!(page_content(&out).contains("80 40 l"));
    }

    /// REQ-PGE-270: an annotation and form field that intersect a mark are removed, value included.
    #[test]
    fn exact_removal_drops_annotations_and_fields_under_the_mark() {
        let src = page_pdf(
            &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"),
            true,
            true,
        );
        assert!(leaks(&src), "fixture must contain the secret");
        let out = remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        assert!(!leaks(&out));
        let doc = Document::load_mem(&out).unwrap();
        let page = doc.get_pages()[&1];
        assert!(doc.get_page_annotations(page).unwrap().is_empty());
    }

    /// REQ-PGE-270, REQ-PGE-250: popups, replies, parent field values and tags of removed
    /// annotations leave the file too, also when they sit outside the mark.
    #[test]
    fn exact_removal_drops_everything_linked_to_removed_annotations() {
        let src = edited("BT /F1 24 Tf 20 20 Td (keep) Tj ET", |doc, page| {
            let secret = || Object::string_literal(SECRET);
            let corner = || vec![195.into(), 0.into(), 200.into(), 5.into()];
            let field = doc.new_object_id();
            let widget = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "Parent" => field, "P" => page,
                "Rect" => vec![10.into(), 55.into(), 190.into(), 85.into()],
            });
            doc.objects.insert(field, dictionary! {
                "FT" => "Tx", "T" => Object::string_literal("f"), "V" => secret(), "Kids" => vec![widget.into()],
            }.into());
            let note = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Text", "P" => page,
                "Rect" => vec![20.into(), 60.into(), 30.into(), 70.into()],
            });
            let popup = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Popup", "Parent" => note, "Contents" => secret(), "Rect" => corner(),
            });
            let reply = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Text", "IRT" => note, "Contents" => secret(), "Rect" => corner(),
            });
            let objr =
                doc.add_object(dictionary! { "Type" => "OBJR", "Obj" => widget, "Pg" => page });
            let elem = doc.add_object(dictionary! {
                "Type" => "StructElem", "S" => "Form", "ActualText" => secret(), "Pg" => page, "K" => vec![objr.into()],
            });
            let tree = doc
                .add_object(dictionary! { "Type" => "StructTreeRoot", "K" => vec![elem.into()] });
            doc.get_dictionary_mut(page).unwrap().set(
                "Annots",
                vec![widget.into(), note.into(), popup.into(), reply.into()],
            );
            let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
            let catalog = doc.get_dictionary_mut(root).unwrap();
            catalog.set("AcroForm", dictionary! { "Fields" => vec![field.into()] });
            catalog.set("StructTreeRoot", tree);
            catalog.set("MarkInfo", dictionary! { "Marked" => true });
        });
        assert!(leaks(&src), "fixture must contain the secret");
        let out = remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        assert!(!leaks(&out));
        let doc = Document::load_mem(&out).unwrap();
        assert!(doc
            .get_page_annotations(doc.get_pages()[&1])
            .unwrap()
            .is_empty());
        assert!(doc.catalog().unwrap().get(b"StructTreeRoot").is_err());
    }

    /// REQ-PGE-310: content that cannot be removed exactly returns no output, so the caller rasterizes.
    #[test]
    fn content_without_exact_removal_falls_back_to_raster() {
        let no_widths = page_pdf(
            &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"),
            false,
            false,
        );
        assert!(remove_under_marks(&no_widths, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
        for (key, value) in [
            ("SMask", Object::Null),
            ("Filter", "DCTDecode".into()),
            ("BitsPerComponent", 16.into()),
            ("ColorSpace", "Indexed".into()),
        ] {
            let image = with_resource("q 60 0 0 60 10 40 cm /Im0 Do Q", "XObject", "Im0", |doc| {
                let mut dict = rgb_image(1, 1);
                dict.set(key, value);
                doc.add_object(Stream::new(dict, vec![0; 3])).into()
            });
            assert!(
                remove_under_marks(&image, 0, &[MARK], BLACK)
                    .unwrap()
                    .is_none(),
                "{key}"
            );
        }
    }

    /// REQ-PGE-280: the fill color maps to each color space of an image, black stays black.
    #[test]
    fn fill_pixel_follows_the_image_color_space() {
        assert_eq!(fill_pixel(BLACK, 1), [0]);
        assert_eq!(fill_pixel(BLACK, 3), [0, 0, 0]);
        assert_eq!(fill_pixel(BLACK, 4), [0, 0, 0, 255]);
        assert_eq!(fill_pixel([255, 0, 0], 1), [76]);
        assert_eq!(fill_pixel([255, 0, 0], 3), [255, 0, 0]);
        assert_eq!(fill_pixel([255, 0, 0], 4), [0, 255, 255, 0]);
    }

    /// REQ-PGE-260: image pixels inside a mark are set to the fill color in the saved file, the
    /// original pixels leave the file, and the pixels and content outside the mark stay.
    #[test]
    fn exact_removal_fills_image_pixels_under_the_mark() {
        let src = with_resource(
            "q 200 0 0 100 0 0 cm /Im1 Do Q BT /F1 24 Tf 20 20 Td (keep) Tj ET",
            "XObject",
            "Im1",
            |doc| {
                let pixels = [&b"SECRETPIXELS"[..], b"keep-pixels!"].concat();
                let mut stream = Stream::new(rgb_image(4, 2), pixels);
                stream.compress().unwrap();
                doc.add_object(stream).into()
            },
        );
        let out = remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        let doc = Document::load_mem(&out).unwrap();
        let streams: Vec<Vec<u8>> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .map(|s| s.get_plain_content().unwrap())
            .collect();
        assert!(!streams.iter().any(|s| s.windows(6).any(|w| w == b"SECRET")));
        let mut filled = vec![0u8; 12];
        filled.extend_from_slice(b"keep-pixels!");
        assert!(streams.contains(&filled));
        let content = page_content(&out);
        assert!(content.contains("/Im1 Do"), "{content}");
        assert!(content.contains("(keep) Tj"), "{content}");
    }

    /// REQ-PGE-250, REQ-PGE-310: text in a form XObject under a mark falls back to raster,
    /// also when the form box clips the text out of sight.
    #[test]
    fn form_content_under_the_mark_falls_back_to_raster() {
        let shown = format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET");
        for own in [true, false] {
            let src = with_form(&shown, [0, 0, 5, 5], own);
            assert!(leaks(&src), "fixture must contain the secret");
            assert!(
                remove_under_marks(&src, 0, &[MARK], BLACK)
                    .unwrap()
                    .is_none(),
                "{own}"
            );
        }
        let cycle = with_form("/Fm0 Do", [0, 0, 5, 5], false);
        assert!(remove_under_marks(&cycle, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-310: content that decompresses beyond the size limit falls back to raster instead of
    /// exhausting memory, in the page and in form XObjects.
    #[test]
    fn oversized_content_falls_back_to_raster() {
        let huge = format!(
            "BT /F1 24 Tf 20 20 Td (keep) Tj ET{}",
            " ".repeat(MAX_CONTENT + 1)
        );
        let page = edited("", |doc, page| {
            let mut stream = Stream::new(dictionary! {}, huge.clone().into_bytes());
            stream.compress().unwrap();
            let contents = doc.add_object(stream);
            doc.get_dictionary_mut(page)
                .unwrap()
                .set("Contents", contents);
        });
        assert!(page.len() < MAX_CONTENT / 100, "{}", page.len());
        assert!(remove_under_marks(&page, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
        let form = with_form(&huge, [0, 0, 5, 5], true);
        assert!(remove_under_marks(&form, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-260, REQ-PGE-310: a path or text painted with a pattern under a mark falls back to raster,
    /// because the pattern content would stay in the page resources.
    #[test]
    fn pattern_paint_under_the_mark_falls_back_to_raster() {
        let pattern = |doc: &mut Document| {
            let mut dict = secret_form("Pattern");
            dict.remove(b"Subtype");
            let shown = format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET");
            doc.add_object(Stream::new(dict, shown.into_bytes())).into()
        };
        for content in [
            "/Pattern cs /P0 scn 30 60 20 20 re f",
            "/Pattern CS /P0 SCN 2 w 30 60 m 80 80 l S",
            "/Pattern cs /P0 scn BT /F1 24 Tf 20 60 Td (x) Tj ET",
        ] {
            let src = with_resource(content, "Pattern", "P0", pattern);
            assert!(
                remove_under_marks(&src, 0, &[MARK], BLACK)
                    .unwrap()
                    .is_none(),
                "{content}"
            );
        }
        let reset = with_resource(
            "/Pattern cs /P0 scn 0 g 30 60 20 20 re f",
            "Pattern",
            "P0",
            pattern,
        );
        assert!(remove_under_marks(&reset, 0, &[MARK], BLACK)
            .unwrap()
            .is_some());
    }

    /// REQ-PGE-260, REQ-PGE-310: content under a mark painted through a soft mask, or a soft mask
    /// whose own content lies under a mark, falls back to raster.
    #[test]
    fn soft_mask_under_the_mark_falls_back_to_raster() {
        let state = |g: &str| {
            let g = g.as_bytes().to_vec();
            move |doc: &mut Document| {
                let mut form = secret_form("XObject");
                form.set(
                    "Resources",
                    dictionary! { "Font" => dictionary! { "F1" => helvetica() } },
                );
                let g = doc.add_object(Stream::new(form, g));
                dictionary! {
                    "Type" => "ExtGState",
                    "SMask" => dictionary! { "Type" => "Mask", "S" => "Luminosity", "G" => g },
                }
                .into()
            }
        };
        let shown = format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET");
        for (content, g) in [
            ("/GS0 gs 30 60 20 20 re f", "0 0 1 1 re f"),
            ("/GS0 gs 1 1 2 2 re f", shown.as_str()),
        ] {
            let src = with_resource(content, "ExtGState", "GS0", state(g));
            assert!(
                remove_under_marks(&src, 0, &[MARK], BLACK)
                    .unwrap()
                    .is_none(),
                "{content}"
            );
        }
        let none = with_resource("/GS0 gs 30 60 20 20 re f", "ExtGState", "GS0", |_| {
            dictionary! { "Type" => "ExtGState", "SMask" => "None" }.into()
        });
        assert!(remove_under_marks(&none, 0, &[MARK], BLACK)
            .unwrap()
            .is_some());
    }

    /// REQ-PGE-250, REQ-PGE-310: text in a Type 3 font falls back to raster, because its glyphs are content streams.
    #[test]
    fn type3_text_falls_back_to_raster() {
        let src = font_edited(&format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"), |f| {
            f.set("Subtype", "Type3");
            f.set(
                "FontMatrix",
                [0.001, 0.0, 0.0, 0.001, 0.0, 0.0]
                    .map(Object::Real)
                    .to_vec(),
            );
            f.set("FontBBox", [0, 0, 1000, 1000].map(Object::from).to_vec());
            f.set("CharProcs", dictionary! {});
        });
        assert!(remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-290: the output holds no bytes of an earlier revision that the redaction replaced.
    #[test]
    fn incremental_revision_leaves_no_earlier_bytes() {
        let base = page_pdf(
            &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"),
            true,
            false,
        );
        let doc = Document::load_mem(&base).unwrap();
        let contents = doc.get_page_contents(doc.get_pages()[&1])[0];
        let revised = append_revision(
            &base,
            contents.0,
            b"<< /Length 35 >>\nstream\nBT /F1 24 Tf 20 60 Td (keep) Tj ET\nendstream",
        );
        assert!(raw_leaks(&revised), "earlier revision must hold the secret");
        let out = remove_under_marks(&revised, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        assert!(!raw_leaks(&out));
        assert!(!leaks(&out));
    }

    /// REQ-PGE-310: a rotated page falls back to raster, also when /Rotate is a real number.
    #[test]
    fn rotated_page_falls_back_to_raster() {
        let src = edited(
            &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"),
            |doc, page| {
                doc.get_dictionary_mut(page)
                    .unwrap()
                    .set("Rotate", Object::Real(90.5));
            },
        );
        assert!(remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-260, REQ-PGE-310: a path under a mark that another operator interrupts before painting falls back to raster.
    #[test]
    fn interrupted_path_under_the_mark_falls_back_to_raster() {
        for content in ["30 60 m 80 80 l 0 0 1 RG S", "30 60 m 80 80 l"] {
            let src = page_pdf(content, true, false);
            assert!(
                remove_under_marks(&src, 0, &[MARK], BLACK)
                    .unwrap()
                    .is_none(),
                "{content}"
            );
        }
        let away = page_pdf("1 1 m 5 5 l 0 0 1 RG S", true, false);
        assert!(remove_under_marks(&away, 0, &[MARK], BLACK)
            .unwrap()
            .is_some());
    }

    /// REQ-PGE-250: a glyph whose font box reaches into the mark is removed, though its baseline lies outside.
    #[test]
    fn exact_removal_uses_the_font_box_height() {
        let src = font_edited(&format!("BT /F1 12 Tf 20 20 Td ({SECRET}) Tj ET"), |f| {
            f.set(
                "FontDescriptor",
                dictionary! {
                    "Type" => "FontDescriptor", "FontName" => "Helvetica",
                    "FontBBox" => [-200, -500, 1200, 3000].map(Object::from).to_vec(),
                },
            );
        });
        assert!(leaks(&src), "fixture must contain the secret");
        let out = remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        assert!(!leaks(&out));
    }

    /// REQ-PGE-310: a content stream that does not parse to its end falls back to raster, so no content is lost.
    #[test]
    fn unparseable_content_falls_back_to_raster() {
        let src = page_pdf(
            &format!(
                "BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET ] BT /F1 24 Tf 20 20 Td (keep me) Tj ET"
            ),
            true,
            false,
        );
        assert!(remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-300: a file attachment that the structure tree still references leaves the file.
    #[test]
    fn sanitize_drops_attachments_referenced_by_tags() {
        let src = edited("BT /F1 24 Tf 20 20 Td (keep me) Tj ET", |doc, page| {
            let data = doc.add_object(Stream::new(
                dictionary! { "Type" => "EmbeddedFile" },
                SECRET.as_bytes().to_vec(),
            ));
            let spec = doc.add_object(dictionary! {
                "Type" => "Filespec", "F" => Object::string_literal("a.txt"), "EF" => dictionary! { "F" => data },
            });
            let clip = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "FileAttachment", "FS" => spec, "P" => page,
                "Rect" => vec![0.into(), 0.into(), 10.into(), 10.into()],
            });
            let objr = doc.add_object(dictionary! { "Type" => "OBJR", "Obj" => clip });
            let elem = doc.add_object(dictionary! {
                "Type" => "StructElem", "S" => "Annot", "Pg" => page, "K" => vec![objr.into()],
            });
            let tree = doc
                .add_object(dictionary! { "Type" => "StructTreeRoot", "K" => vec![elem.into()] });
            doc.get_dictionary_mut(page)
                .unwrap()
                .set("Annots", vec![clip.into()]);
            let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
            doc.get_dictionary_mut(root)
                .unwrap()
                .set("StructTreeRoot", tree);
        });
        assert!(leaks(&src), "fixture must contain the secret");
        assert!(!leaks(&sanitize(&src).unwrap()));
    }

    /// REQ-PGE-300: sanitize drops file attachments and script keys of stream objects, and keeps other annotations.
    #[test]
    fn sanitize_drops_only_attachments_and_script_keys() {
        let src = edited("BT /F1 24 Tf 20 20 Td (keep me) Tj ET", |doc, page| {
            let link = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 90.into(), 10.into(), 100.into()],
            });
            let file = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "FileAttachment", "Rect" => vec![0.into(), 0.into(), 10.into(), 10.into()],
            });
            doc.get_dictionary_mut(page)
                .unwrap()
                .set("Annots", vec![link.into(), file.into()]);
            let stash = doc.add_object(Stream::new(
                dictionary! { "JS" => Object::string_literal(SECRET) },
                b"x".to_vec(),
            ));
            let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
            doc.get_dictionary_mut(root).unwrap().set("Stash", stash);
        });
        assert!(leaks(&src), "fixture must contain the secret");
        let out = sanitize(&src).unwrap();
        assert!(!leaks(&out));
        let doc = Document::load_mem(&out).unwrap();
        let page = doc.get_pages()[&1];
        let annots = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(annots.len(), 1);
    }

    /// REQ-PGE-270: annotations outside the mark stay, whether stored as references or as direct dictionaries.
    #[test]
    fn annotations_outside_the_mark_stay() {
        let src = edited("BT /F1 24 Tf 20 20 Td (keep) Tj ET", |doc, page| {
            let link = |rect: [i32; 4]| {
                dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => rect.map(Object::from).to_vec() }
            };
            let outside = doc.add_object(link([150, 0, 190, 10]));
            let inside = doc.add_object(link([20, 60, 30, 70]));
            let direct = Object::Dictionary(link([0, 0, 5, 5]));
            doc.get_dictionary_mut(page)
                .unwrap()
                .set("Annots", vec![outside.into(), direct, inside.into()]);
        });
        let out = remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .expect("exact removal");
        let doc = Document::load_mem(&out).unwrap();
        let page = doc.get_pages()[&1];
        let annots = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(annots.len(), 2);
    }

    /// REQ-PGE-270: resources of a page and its parent merge, and the page entry wins on a name clash.
    #[test]
    fn inherited_resources_merge_with_page_entries_first() {
        let src = edited("", |doc, page| {
            let pages = doc
                .get_dictionary(page)
                .unwrap()
                .get(b"Parent")
                .unwrap()
                .as_reference()
                .unwrap();
            let own = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => 1 } });
            let parent =
                doc.add_object(dictionary! { "Font" => dictionary! { "F1" => 2, "F2" => 3 } });
            doc.get_dictionary_mut(page).unwrap().set("Resources", own);
            doc.get_dictionary_mut(pages)
                .unwrap()
                .set("Resources", parent);
        });
        let doc = Document::load_mem(&src).unwrap();
        let res = merged_resources(&doc, doc.get_pages()[&1]);
        let fonts = res.get(b"Font").unwrap().as_dict().unwrap();
        assert_eq!(fonts.get(b"F1").unwrap().as_i64().unwrap(), 1);
        assert_eq!(fonts.get(b"F2").unwrap().as_i64().unwrap(), 3);
    }

    /// REQ-PGE-250: a form matrix places the form content, so text outside the mark stays and the form is kept.
    #[test]
    fn form_matrix_moves_content_out_of_the_mark() {
        let src = with_resource("q /Fm0 Do Q", "XObject", "Fm0", |doc| {
            let form = Stream::new(
                dictionary! {
                    "Type" => "XObject", "Subtype" => "Form",
                    "BBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
                    "Matrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 0.into(), (-100).into()],
                    "Resources" => dictionary! { "Font" => dictionary! { "F1" => helvetica() } },
                },
                b"BT /F1 24 Tf 20 60 Td (keep) Tj ET".to_vec(),
            );
            doc.add_object(form).into()
        });
        assert!(remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .is_some());
    }

    /// REQ-PGE-310: a soft mask that is neither the name None nor a dictionary falls back to raster.
    #[test]
    fn soft_mask_names_other_than_none_fall_back() {
        let src = with_resource("/GS0 gs 30 60 20 20 re f", "ExtGState", "GS0", |_| {
            dictionary! { "Type" => "ExtGState", "SMask" => "Luminosity" }.into()
        });
        assert!(remove_under_marks(&src, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-260: every image pixel under a mark takes the fill color.
    #[test]
    fn image_pixels_under_a_full_page_mark_all_take_the_fill() {
        let src = with_resource("q 200 0 0 100 0 0 cm /Im1 Do Q", "XObject", "Im1", |doc| {
            doc.add_object(Stream::new(rgb_image(2, 2), vec![7; 12]))
                .into()
        });
        let out = remove_under_marks(&src, 0, &[[0.0, 0.0, 200.0, 100.0]], BLACK)
            .unwrap()
            .expect("exact removal");
        assert!(stream_bytes(&out).contains(&vec![0; 12]));
    }

    /// REQ-PGE-280: gray and CMYK images take the fill in their own channel count.
    #[test]
    fn gray_and_cmyk_images_take_the_fill_in_their_channels() {
        for (space, data, want) in [
            ("DeviceGray", vec![0x80], vec![0]),
            ("DeviceCMYK", vec![1, 2, 3, 4], vec![0, 0, 0, 255]),
        ] {
            let src = with_resource("q 60 0 0 60 10 40 cm /Im1 Do Q", "XObject", "Im1", |doc| {
                let mut dict = rgb_image(1, 1);
                dict.set("ColorSpace", space);
                doc.add_object(Stream::new(dict, data)).into()
            });
            let out = remove_under_marks(&src, 0, &[MARK], BLACK)
                .unwrap()
                .expect(space);
            assert!(stream_bytes(&out).contains(&want), "{space}");
        }
    }

    /// REQ-PGE-310: images with a Flate filter stay exact, other filters and short data fall back to raster.
    #[test]
    fn image_filters_are_limited_to_flate() {
        let flate = |array: bool| {
            with_resource(
                "q 60 0 0 60 10 40 cm /Im1 Do Q",
                "XObject",
                "Im1",
                move |doc| {
                    let mut stream = Stream::new(rgb_image(16, 16), vec![9; 768]);
                    stream.compress().unwrap();
                    assert!(stream.dict.has(b"Filter"));
                    if array {
                        stream.dict.set("Filter", vec!["FlateDecode".into()]);
                    }
                    doc.add_object(stream).into()
                },
            )
        };
        for array in [false, true] {
            let src = flate(array);
            assert!(
                remove_under_marks(&src, 0, &[MARK], BLACK)
                    .unwrap()
                    .is_some(),
                "{array}"
            );
        }
        let hex = with_resource("q 60 0 0 60 10 40 cm /Im1 Do Q", "XObject", "Im1", |doc| {
            let mut stream = Stream::new(rgb_image(1, 1), b"0A0B0C>".to_vec());
            stream.dict.set("Filter", "ASCIIHexDecode");
            doc.add_object(stream).into()
        });
        assert!(remove_under_marks(&hex, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
        let hex_array = with_resource("q 60 0 0 60 10 40 cm /Im1 Do Q", "XObject", "Im1", |doc| {
            let mut stream = Stream::new(rgb_image(1, 1), b"0A0B0C>".to_vec());
            stream.dict.set("Filter", vec!["ASCIIHexDecode".into()]);
            doc.add_object(stream).into()
        });
        assert!(remove_under_marks(&hex_array, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
        let short = with_resource("q 60 0 0 60 10 40 cm /Im1 Do Q", "XObject", "Im1", |doc| {
            doc.add_object(Stream::new(rgb_image(2, 2), vec![0; 6]))
                .into()
        });
        assert!(remove_under_marks(&short, 0, &[MARK], BLACK)
            .unwrap()
            .is_none());
    }

    /// REQ-PGE-260: a path box is the transformed rectangle corners, and the page frame needs positive extent.
    #[test]
    fn transforms_and_frames_keep_their_corners() {
        assert_eq!(
            mul(
                [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
                [7.0, 8.0, 9.0, 10.0, 11.0, 12.0]
            ),
            [25.0, 28.0, 57.0, 64.0, 100.0, 112.0]
        );
        assert_eq!(
            bbox([2.0, 1.0, 3.0, 4.0, 10.0, 20.0], [0.0, 0.0, 1.0, 1.0]),
            [10.0, 20.0, 15.0, 25.0]
        );
        assert_eq!(
            to_user([5.0, 5.0, 205.0, 105.0], [10.0, 20.0, 30.0, 40.0]),
            [15.0, 45.0, 45.0, 85.0]
        );
        assert_eq!(
            dict_rect(
                &dictionary! { "Rect" => vec![10.into(), 20.into(), 5.into(), 2.into()] },
                b"Rect"
            ),
            Some([5.0, 2.0, 10.0, 20.0])
        );
        assert_eq!(dict_rect(&dictionary! {}, b"Rect"), None);
    }

    /// REQ-PGE-260: a matrix inverts exactly, and singular or subnormal determinants have no inverse.
    #[test]
    fn invert_matches_closed_form() {
        let inv = invert([2.0, 1.0, 3.0, 4.0, 5.0, 6.0]).unwrap();
        approx(&inv, &[0.8, -0.2, -0.6, 0.4, -0.4, -1.4]);
        assert!(invert([1.0, 2.0, 2.0, 4.0, 0.0, 0.0]).is_none());
        assert!(invert([1e-20, 0.0, 0.0, 1e-20, 0.0, 0.0]).is_none());
    }

    /// REQ-PGE-250: a page frame needs a positive width and height, inside both MediaBox and CropBox.
    #[test]
    fn page_frame_needs_positive_extent() {
        fn frame_of(bytes: &[u8]) -> Option<[f32; 4]> {
            let doc = Document::load_mem(bytes).unwrap();
            page_frame(&doc, doc.get_pages()[&1])
        }
        assert_eq!(
            frame_of(&boxed("", "MediaBox", [0, 0, 200, 100])),
            Some([0.0, 0.0, 200.0, 100.0])
        );
        assert_eq!(frame_of(&boxed("", "MediaBox", [0, 0, 0, 100])), None);
        assert_eq!(frame_of(&boxed("", "MediaBox", [0, 0, 200, 0])), None);
        assert_eq!(frame_of(&boxed("", "CropBox", [50, 0, 50, 100])), None);
    }
}
