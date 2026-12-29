mod appearance;
mod images;

pub use images::{add_image, embed_image};

use crate::geom::{geometry, top_left, Geometry};
use crate::util::{
    bad, contains_bytes, decode, dict_floats, dict_rect, encode, load_editable, looks_complete_pdf,
    page_id, pdf_date_time, pdf_nums, save_doc,
};
use annowltate_domain::Result;
use appearance::{
    appearance, font_size, free_text_border, free_text_da, old_ap_matrix, replace_appearance,
    set_matrix,
};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Rect,
    Ellipse,
    Ink(Vec<[f32; 2]>),
    Line([[f32; 2]; 2], bool),
    Note(String),
    FreeText(String),
}

const FLAG_PRINT: i64 = 4;
const FLAG_POPUP: i64 = 28;
const NOTE_SIZE: f32 = 24.0;
const POPUP_SIZE: [f32; 2] = [200.0, 100.0];
const DEFAULT_FONT_SIZE: f32 = 12.0;
const UNSET_AUTHOR: &str = "Anonymous";

const WRITTEN: [&[u8]; 10] = [
    b"Text",
    b"Square",
    b"Circle",
    b"Ink",
    b"Line",
    b"FreeText",
    b"Highlight",
    b"Underline",
    b"StrikeOut",
    b"Squiggly",
];
const EDITABLE: [&[u8]; 7] = [
    b"Highlight",
    b"Underline",
    b"StrikeOut",
    b"Text",
    b"FreeText",
    b"Square",
    b"Circle",
];
const MARKUP: [&[u8]; 4] = [b"Highlight", b"Underline", b"StrikeOut", b"Squiggly"];
const KEEP: [&[u8]; 3] = [b"Link", b"Widget", b"Popup"];

fn arrow_head(width: f32) -> f32 {
    6.0 + 3.0 * width
}

fn unit(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|v| f32::from(v) / 255.0)
}

fn stroke_width(d: &Dictionary) -> f32 {
    d.get(b"BS")
        .and_then(Object::as_dict)
        .and_then(|b| b.get(b"W"))
        .ok()
        .and_then(|o| o.as_float().ok())
        .unwrap_or(1.0)
}

fn set_stroke_width(d: &mut Dictionary, width: f32) {
    let mut bs = d
        .get(b"BS")
        .and_then(Object::as_dict)
        .cloned()
        .unwrap_or_else(|_| Dictionary::new());
    bs.set("W", width);
    d.set("BS", bs);
}

fn is_arrow(d: &Dictionary) -> bool {
    d.get(b"LE")
        .and_then(Object::as_array)
        .ok()
        .and_then(|a| a.get(1))
        .and_then(|o| o.as_name().ok())
        == Some(b"OpenArrow")
}

fn points_bbox(pts: &[(f32, f32)], pad: f32) -> [f32; 4] {
    let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let max_x = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    [min_x - pad, min_y - pad, max_x + pad, max_y + pad]
}

fn populate_shape(
    d: &mut Dictionary,
    shape: &Shape,
    g: &Geometry,
    rect: [f32; 4],
    c: [f32; 3],
    width: f32,
) -> Result<Option<[f32; 6]>> {
    let pad = width.max(1.0);
    let [u, v, w, h] = rect;
    let corners = [g.map(u, v), g.map(u + w, v + h)];
    match shape {
        Shape::Rect | Shape::Ellipse => {
            d.set(
                "Subtype",
                if *shape == Shape::Rect {
                    "Square"
                } else {
                    "Circle"
                },
            );
            d.set("Rect", pdf_nums(&points_bbox(&corners, pad)));
            Ok(None)
        }
        Shape::Line(ends, arrow) => {
            let mapped = [g.map(ends[0][0], ends[0][1]), g.map(ends[1][0], ends[1][1])];
            let grow = if *arrow { arrow_head(width) } else { 0.0 };
            let bbox = points_bbox(&mapped, pad + grow);
            d.set("Subtype", "Line");
            d.set(
                "L",
                pdf_nums(&[mapped[0].0, mapped[0].1, mapped[1].0, mapped[1].1]),
            );
            d.set(
                "LE",
                vec![
                    Object::Name(b"None".to_vec()),
                    Object::Name(if *arrow {
                        b"OpenArrow".to_vec()
                    } else {
                        b"None".to_vec()
                    }),
                ],
            );
            d.set("Rect", pdf_nums(&bbox));
            Ok(None)
        }
        Shape::Ink(pts) => {
            if pts.len() < 2 {
                return Err(bad("ink needs two points"));
            }
            let mapped: Vec<(f32, f32)> = pts.iter().map(|p| g.map(p[0], p[1])).collect();
            let flat: Vec<Object> = mapped
                .iter()
                .flat_map(|p| [p.0.into(), p.1.into()])
                .collect();
            d.set("Subtype", "Ink");
            d.set("InkList", vec![Object::Array(flat)]);
            d.set("Rect", pdf_nums(&points_bbox(&mapped, pad)));
            Ok(None)
        }
        Shape::Note(text) => {
            d.set("Subtype", "Text");
            d.set("Name", "Note");
            d.set("Contents", Object::string_literal(encode(text)));
            d.set("Rect", pdf_nums(&g.user_rect(u, v, NOTE_SIZE, NOTE_SIZE)));
            Ok(None)
        }
        Shape::FreeText(text) => {
            d.set("Subtype", "FreeText");
            d.set("Contents", Object::string_literal(encode(text)));
            d.set(
                "DA",
                Object::string_literal(free_text_da(c, DEFAULT_FONT_SIZE, None)),
            );
            let size = [w.max(20.0), h.max(16.0)];
            d.set("Rect", pdf_nums(&g.user_rect(u, v, size[0], size[1])));
            Ok(Some(g.form_matrix(u, v, size[1])))
        }
    }
}

/// REQ-ANN-80, REQ-FRM-120, REQ-FRM-130
/// Adds an annotation with the standard keys and an appearance stream (REQ-ANN-150, REQ-ANN-200). `rect` is `[x, y, w, h]` from the top-left of the displayed page, in points.
#[allow(clippy::too_many_arguments)]
pub fn add(
    bytes: &[u8],
    page: u32,
    shape: &Shape,
    rect: [f32; 4],
    rgb: [u8; 3],
    width: f32,
    opacity: f32,
    author: &str,
) -> Result<Vec<u8>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let g = geometry(&doc, pid)?;
    let c = unit(rgb);
    let mut d = dictionary! {
        "Type" => "Annot",
        "F" => FLAG_PRINT,
        "C" => pdf_nums(&c),
        "CA" => opacity,
        "Contents" => Object::string_literal(""),
        "BS" => dictionary! { "W" => width },
    };
    stamp(&mut d, author);
    let matrix = populate_shape(&mut d, shape, &g, rect, c, width)?;
    if let Some(ap) = appearance(&mut doc, &d)? {
        if let (Some(m), Object::Reference(r)) = (matrix, &ap) {
            set_matrix(&mut doc, *r, m);
        }
        d.set("AP", dictionary! { "N" => ap });
    }
    let annot = doc.add_object(d);
    push_annots(&mut doc, pid, &[annot])?;
    if matches!(shape, Shape::Note(_)) {
        add_popup(&mut doc, pid, annot, author)?;
    }
    save_doc(doc)
}

fn annots_of(doc: &Document, pid: ObjectId) -> Result<Vec<Object>> {
    match doc.get_dictionary(pid).map_err(bad)?.get(b"Annots") {
        Ok(o) => Ok(doc
            .dereference(o)
            .map_err(bad)?
            .1
            .as_array()
            .map_err(bad)?
            .clone()),
        Err(_) => Ok(Vec::new()),
    }
}

/// Index of the topmost editable annotation that contains the page point `(x, y)`.
fn hit_annot(doc: &Document, annots: &[Object], x: f32, y: f32) -> Option<usize> {
    annots.iter().rposition(|o| {
        let Ok((_, Object::Dictionary(d))) = doc.dereference(o) else {
            return false;
        };
        if d.get(b"Subtype")
            .and_then(Object::as_name)
            .is_ok_and(|n| KEEP.contains(&n))
        {
            return false;
        }
        let Ok(Object::Array(r)) = d.get(b"Rect").and_then(|r| doc.dereference(r).map(|x| x.1))
        else {
            return false;
        };
        let v: Vec<f32> = r.iter().filter_map(|o| o.as_float().ok()).collect();
        v.len() == 4
            && x >= v[0].min(v[2])
            && x <= v[0].max(v[2])
            && y >= v[1].min(v[3])
            && y <= v[1].max(v[3])
    })
}

fn open_page(bytes: &[u8], page: u32) -> Result<(Document, ObjectId)> {
    let doc = load_editable(bytes)?;
    let pid = page_id(&doc, page)?;
    Ok((doc, pid))
}

/// Removes the topmost annotation under the point `(u, v)` (displayed page, from the top-left). Returns `None` if none is hit.
pub fn remove_at(bytes: &[u8], page: u32, u: f32, v: f32) -> Result<Option<Vec<u8>>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let (x, y) = geometry(&doc, pid)?.map(u, v);
    let annots = annots_of(&doc, pid)?;
    let Some(hit) = hit_annot(&doc, &annots, x, y) else {
        return Ok(None);
    };
    drop_annot(&mut doc, pid, hit)?;
    Ok(Some(save_doc(doc)?))
}

fn is_popup_of(doc: &Document, o: &Object, parent: ObjectId) -> bool {
    o.as_reference()
        .ok()
        .and_then(|id| doc.get_dictionary(id).ok())
        .is_some_and(|d| {
            d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Popup")
                && d.get(b"Parent").and_then(Object::as_reference).ok() == Some(parent)
        })
}

/// REQ-ANN-100
/// Removes the annotation at `index` of the page's `Annots` array together with its popups.
fn drop_annot(doc: &mut Document, pid: ObjectId, index: usize) -> Result<()> {
    let mut rest = annots_of(doc, pid)?;
    let gone = rest.remove(index);
    if let Ok(parent) = gone.as_reference() {
        let d: &Document = doc;
        rest.retain(|o| !is_popup_of(d, o, parent));
    }
    let page_dict = doc.get_dictionary_mut(pid).map_err(bad)?;
    match page_dict.get(b"Annots") {
        Ok(Object::Reference(r)) => {
            let r = *r;
            doc.objects.insert(r, Object::Array(rest));
        }
        _ => page_dict.set("Annots", rest),
    }
    doc.prune_objects();
    Ok(())
}

fn is_kept(doc: &Document, o: &Object) -> bool {
    doc.dereference(o)
        .ok()
        .and_then(|(_, o)| o.as_dict().ok())
        .and_then(|d| d.get(b"Subtype").and_then(Object::as_name).ok())
        .is_some_and(|n| KEEP.contains(&n))
}

fn touch(d: &mut Dictionary) {
    d.set(
        "M",
        Object::string_literal(pdf_date_time(SystemTime::now())),
    );
}

fn stamp(d: &mut Dictionary, author: &str) {
    let author = if author.trim().is_empty() {
        UNSET_AUTHOR
    } else {
        author
    };
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_nanos());
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    d.set(
        "NM",
        Object::string_literal(format!("annowltate-{nanos:x}-{n:x}")),
    );
    d.set("T", Object::string_literal(encode(author)));
    d.set(
        "CreationDate",
        Object::string_literal(pdf_date_time(SystemTime::now())),
    );
    touch(d);
}

fn push_annots(doc: &mut Document, pid: ObjectId, ids: &[ObjectId]) -> Result<()> {
    let new: Vec<Object> = ids.iter().map(|&i| i.into()).collect();
    let page_dict: &mut Dictionary = doc.get_dictionary_mut(pid).map_err(bad)?;
    match page_dict.get_mut(b"Annots") {
        Ok(Object::Array(a)) => a.extend(new),
        Ok(Object::Reference(r)) => {
            let r = *r;
            match doc.get_object_mut(r) {
                Ok(Object::Array(a)) => a.extend(new),
                _ => return Err(bad("bad Annots")),
            }
        }
        _ => page_dict.set("Annots", new),
    }
    Ok(())
}

/// REQ-ANN-230
fn add_popup(doc: &mut Document, pid: ObjectId, parent: ObjectId, author: &str) -> Result<()> {
    let r = dict_floats(doc.get_dictionary(parent).map_err(bad)?, b"Rect");
    let [_, _, x1, y1] = r[..] else {
        return Err(bad("annotation without Rect"));
    };
    let mut popup = dictionary! {
        "Type" => "Annot",
        "Subtype" => "Popup",
        "Parent" => parent,
        "Open" => false,
        "F" => FLAG_POPUP,
        "Rect" => pdf_nums(&[x1, y1 - POPUP_SIZE[1], x1 + POPUP_SIZE[0], y1]),
        "Contents" => Object::string_literal(""),
    };
    stamp(&mut popup, author);
    let id = doc.add_object(popup);
    doc.get_dictionary_mut(parent)
        .map_err(bad)?
        .set("Popup", id);
    push_annots(doc, pid, &[id])
}

fn text(d: &Dictionary, key: &[u8]) -> String {
    d.get(key)
        .and_then(Object::as_str)
        .map(decode)
        .unwrap_or_default()
}

/// An annotation of a page. `index` is its position in the page's `Annots` array.
/// `rect` and `covered` are `[x, y, width, height]` from the top-left, in PDF points.
#[derive(Debug, Clone, PartialEq)]
pub struct Annot {
    pub page: u32,
    pub index: u32,
    pub kind: String,
    pub contents: String,
    pub author: String,
    pub editable: bool,
    pub rect: [f32; 4],
    pub color: Option<[u8; 3]>,
    pub covered: Option<[f32; 4]>,
}

fn color(d: &Dictionary) -> Option<[u8; 3]> {
    match dict_floats(d, b"C").as_slice() {
        &[r, g, b] => Some([r, g, b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)),
        _ => None,
    }
}

/// REQ-ANN-160
/// Lists every annotation except links, form widgets and popups. Pages are 0-based.
pub fn list(bytes: &[u8]) -> Result<Vec<Annot>> {
    if looks_complete_pdf(bytes)
        && !contains_bytes(bytes, b"/Annots")
        && !contains_bytes(bytes, b"/ObjStm")
    {
        return Ok(Vec::new());
    }
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let mut out = Vec::new();
    for (&number, &pid) in &doc.get_pages() {
        let annots = annots_of(&doc, pid)?;
        if annots.is_empty() {
            continue;
        }
        let g = geometry(&doc, pid)?;
        for (index, o) in annots.iter().enumerate() {
            if is_kept(&doc, o) {
                continue;
            }
            let Ok((_, Object::Dictionary(d))) = doc.dereference(o) else {
                continue;
            };
            let kind = d
                .get(b"Subtype")
                .and_then(Object::as_name)
                .unwrap_or_default();
            let markup = MARKUP.contains(&kind);
            out.push(Annot {
                page: number - 1,
                index: index as u32,
                kind: String::from_utf8_lossy(kind).into_owned(),
                contents: text(d, b"Contents"),
                author: text(d, b"T"),
                editable: EDITABLE.contains(&kind),
                rect: top_left(&g, &dict_floats(d, b"Rect")).unwrap_or_default(),
                color: color(d),
                covered: markup
                    .then(|| top_left(&g, &dict_floats(d, b"QuadPoints")))
                    .flatten(),
            });
        }
    }
    Ok(out)
}

/// Removes the annotation at `index` of a page (see `list`).
pub fn remove_index(bytes: &[u8], page: u32, index: u32) -> Result<Vec<u8>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let annots = annots_of(&doc, pid)?;
    let target = annots
        .get(index as usize)
        .ok_or_else(|| bad("no such annotation"))?;
    if is_kept(&doc, target) {
        return Err(bad("not an annotation"));
    }
    drop_annot(&mut doc, pid, index as usize)?;
    save_doc(doc)
}

/// REQ-ANN-70
/// Sets the `Contents` of an editable annotation. A free text appearance is redrawn with the new text.
pub fn set_contents(bytes: &[u8], page: u32, index: u32, contents: &str) -> Result<Vec<u8>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let annots = annots_of(&doc, pid)?;
    let id = match annots
        .get(index as usize)
        .ok_or_else(|| bad("no such annotation"))?
    {
        Object::Reference(r) => *r,
        _ => return Err(bad("direct annotation")),
    };
    let mut d = doc.get_dictionary(id).map_err(bad)?.clone();
    let kind = d
        .get(b"Subtype")
        .and_then(Object::as_name)
        .map_err(bad)?
        .to_vec();
    if !EDITABLE.contains(&kind.as_slice()) {
        return Err(bad("not editable"));
    }
    d.set("Contents", Object::string_literal(encode(contents)));
    if kind.as_slice() == b"FreeText" && dict_rect(&d, b"Rect").is_some() {
        let matrix = old_ap_matrix(&doc, &d).or(Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        replace_appearance(&mut doc, &mut d, matrix)?;
    }
    touch(&mut d);
    let (popup, author) = (d.has(b"Popup"), text(&d, b"T"));
    *doc.get_dictionary_mut(id).map_err(bad)? = d;
    if !contents.is_empty()
        && !popup
        && (kind.as_slice() == b"Text" || MARKUP.contains(&kind.as_slice()))
    {
        add_popup(&mut doc, pid, id, &author)?;
    }
    save_doc(doc)
}

/// REQ-ANN-240
/// Adds a reply note to the annotation at `index` of the page's `Annots` array. The reply points at its parent with `/IRT` and `/RT /R`.
pub fn reply(bytes: &[u8], page: u32, index: u32, contents: &str, author: &str) -> Result<Vec<u8>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let annots = annots_of(&doc, pid)?;
    let parent = match annots
        .get(index as usize)
        .ok_or_else(|| bad("no such annotation"))?
    {
        Object::Reference(r) => *r,
        _ => return Err(bad("direct annotation")),
    };
    if is_kept(&doc, &annots[index as usize]) {
        return Err(bad("not repliable"));
    }
    let pd = doc.get_dictionary(parent).map_err(bad)?;
    let r = dict_floats(pd, b"Rect");
    let [x0, _, _, y1] = r[..] else {
        return Err(bad("annotation without Rect"));
    };
    let mut d = dictionary! {
        "Type" => "Annot",
        "Subtype" => "Text",
        "Name" => "Note",
        "F" => FLAG_POPUP,
        "IRT" => parent,
        "RT" => "R",
        "C" => pdf_nums(&dict_floats(pd, b"C")),
        "CA" => 1.0,
        "Contents" => Object::string_literal(encode(contents)),
        "Rect" => pdf_nums(&[x0, y1 - NOTE_SIZE, x0 + NOTE_SIZE, y1]),
    };
    stamp(&mut d, author);
    let id = doc.add_object(d);
    push_annots(&mut doc, pid, &[id])?;
    add_popup(&mut doc, pid, id, author)?;
    save_doc(doc)
}

/// Completes the last annotation of the page after an engine appended it: `/F` print, `/NM`, `/T`, `/M`, creation date and `/AP /N`.
pub(crate) fn stamp_last(bytes: &[u8], page: u32, author: &str) -> Result<Vec<u8>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let id = match annots_of(&doc, pid)?.last() {
        Some(Object::Reference(r)) => *r,
        _ => return Err(bad("no annotation")),
    };
    let mut d = doc.get_dictionary(id).map_err(bad)?.clone();
    d.set("F", FLAG_PRINT);
    stamp(&mut d, author);
    replace_appearance(&mut doc, &mut d, None)?;
    *doc.get_dictionary_mut(id).map_err(bad)? = d;
    save_doc(doc)
}

fn remap(d: &mut Dictionary, f: &dyn Fn(f32, f32) -> (f32, f32)) {
    fn pairs(a: &mut [Object], f: &dyn Fn(f32, f32) -> (f32, f32)) {
        for c in a.as_chunks_mut::<2>().0 {
            if let (Ok(x), Ok(y)) = (c[0].as_float(), c[1].as_float()) {
                let (nx, ny) = f(x, y);
                c[0] = nx.into();
                c[1] = ny.into();
            }
        }
    }
    for key in [&b"Rect"[..], b"QuadPoints", b"L", b"Vertices"] {
        if let Ok(Object::Array(a)) = d.get_mut(key) {
            pairs(a, f);
        }
    }
    if let Ok(Object::Array(lists)) = d.get_mut(b"InkList") {
        for l in lists.iter_mut() {
            if let Object::Array(a) = l {
                pairs(a, f);
            }
        }
    }
    if let Ok(Object::Array(a)) = d.get_mut(b"Rect") {
        let r: Vec<f32> = a.iter().filter_map(|o| o.as_float().ok()).collect();
        if let [x0, y0, x1, y1] = r[..] {
            *a = pdf_nums(&[x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]);
        }
    }
}

fn sync_popup(doc: &mut Document, id: ObjectId) {
    let Ok(d) = doc.get_dictionary(id) else {
        return;
    };
    let (popup, r) = (
        d.get(b"Popup").and_then(Object::as_reference),
        dict_floats(d, b"Rect"),
    );
    if let (Ok(popup), [_, _, x1, y1]) = (popup, &r[..]) {
        if let Ok(p) = doc.get_dictionary_mut(popup) {
            p.set(
                "Rect",
                pdf_nums(&[*x1, *y1 - POPUP_SIZE[1], *x1 + POPUP_SIZE[0], *y1]),
            );
        }
    }
}

fn is_resized_note(doc: &Document, d: &Dictionary) -> bool {
    let size = |v: Vec<f32>| (v.len() == 4).then(|| ((v[2] - v[0]).abs(), (v[3] - v[1]).abs()));
    let bbox = d
        .get(b"AP")
        .and_then(Object::as_dict)
        .and_then(|a| a.get(b"N"))
        .and_then(Object::as_reference)
        .and_then(|r| doc.get_object(r))
        .and_then(Object::as_stream)
        .map(|s| dict_floats(&s.dict, b"BBox"));
    match (size(dict_floats(d, b"Rect")), bbox.ok().and_then(size)) {
        (Some(r), Some(b)) => (r.0 - b.0).abs() > 0.01 || (r.1 - b.1).abs() > 0.01,
        _ => true,
    }
}

fn refresh_appearance(doc: &mut Document, id: ObjectId) -> Result<()> {
    let mut d = doc.get_dictionary(id).map_err(bad)?.clone();
    let sub = d
        .get(b"Subtype")
        .and_then(Object::as_name)
        .map_err(bad)?
        .to_vec();
    if !matches!(
        sub.as_slice(),
        b"Square" | b"Circle" | b"Ink" | b"Line" | b"Text"
    ) || (sub.as_slice() == b"Text" && !is_resized_note(doc, &d))
    {
        return Ok(());
    }
    replace_appearance(doc, &mut d, None)?;
    *doc.get_dictionary_mut(id).map_err(bad)? = d;
    Ok(())
}

fn edit_at(
    bytes: &[u8],
    page: u32,
    u: f32,
    v: f32,
    change: impl Fn(&Geometry, &mut Dictionary),
) -> Result<Option<Vec<u8>>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let g = geometry(&doc, pid)?;
    let (x, y) = g.map(u, v);
    let annots = annots_of(&doc, pid)?;
    let Some(hit) = hit_annot(&doc, &annots, x, y) else {
        return Ok(None);
    };
    let id = match &annots[hit] {
        Object::Reference(r) => *r,
        _ => return Err(bad("direct annotation")),
    };
    change(&g, doc.get_dictionary_mut(id).map_err(bad)?);
    touch(doc.get_dictionary_mut(id).map_err(bad)?);
    refresh_appearance(&mut doc, id)?;
    sync_popup(&mut doc, id);
    Ok(Some(save_doc(doc)?))
}

/// REQ-FRM-150
/// Moves the topmost annotation under `(u, v)` by `(du, dv)` displayed-page points. Returns `None` if none is hit.
pub fn move_at(
    bytes: &[u8],
    page: u32,
    u: f32,
    v: f32,
    du: f32,
    dv: f32,
) -> Result<Option<Vec<u8>>> {
    edit_at(bytes, page, u, v, |g, d| {
        let (ox, oy) = g.map(0.0, 0.0);
        let (tx, ty) = g.map(du, dv);
        remap(d, &|x, y| (x + tx - ox, y + ty - oy));
    })
}

/// REQ-FRM-150
/// Drags the bottom-right corner of the annotation under `(u, v)` by `(du, dv)`. The top-left corner stays. Stamps keep their aspect ratio.
pub fn resize_at(
    bytes: &[u8],
    page: u32,
    u: f32,
    v: f32,
    du: f32,
    dv: f32,
) -> Result<Option<Vec<u8>>> {
    edit_at(bytes, page, u, v, |g, d| {
        let Some(r) = dict_rect(d, b"Rect") else {
            return;
        };
        let (a, b) = (g.unmap(r[0], r[1]), g.unmap(r[2], r[3]));
        let (x0, y0) = (a.0.min(b.0), a.1.min(b.1));
        let (w, h) = ((a.0 - b.0).abs(), (a.1 - b.1).abs());
        if w < 1.0 || h < 1.0 {
            return;
        }
        let mut sx = ((w + du) / w).max(0.1);
        let mut sy = ((h + dv) / h).max(0.1);
        if d.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) == Some(b"Stamp") {
            sx = if (sx - 1.0).abs() >= (sy - 1.0).abs() {
                sx
            } else {
                sy
            };
            sy = sx;
        }
        let arrow =
            d.get(b"Subtype").ok().and_then(|o| o.as_name().ok()) == Some(b"Line") && is_arrow(d);
        let sw = stroke_width(d);
        remap(d, &|x, y| {
            let (p, q) = g.unmap(x, y);
            g.map(x0 + (p - x0) * sx, y0 + (q - y0) * sy)
        });
        let (l, r) = (dict_floats(d, b"L"), dict_floats(d, b"Rect"));
        if arrow && l.len() == 4 && r.len() == 4 {
            let m = sw.max(1.0) + arrow_head(sw);
            let heads = [
                l[0].min(l[2]) - m,
                l[1].min(l[3]) - m,
                l[0].max(l[2]) + m,
                l[1].max(l[3]) + m,
            ];
            d.set(
                "Rect",
                pdf_nums(&[
                    r[0].min(heads[0]),
                    r[1].min(heads[1]),
                    r[2].max(heads[2]),
                    r[3].max(heads[3]),
                ]),
            );
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn apply_restyle(
    d: &mut Dictionary,
    sub: &[u8],
    rgb: Option<[u8; 3]>,
    fill: Option<Option<[u8; 3]>>,
    width: f32,
    opacity: f32,
    font_size_pt: Option<f32>,
    border: Option<Option<[u8; 3]>>,
) -> Result<()> {
    let stroked = matches!(sub, b"Square" | b"Circle" | b"Ink" | b"Line");
    let arrow = sub == b"Line" && is_arrow(d);
    let pad = |w: f32| w.max(1.0) + if arrow { arrow_head(w) } else { 0.0 };
    let delta = if stroked {
        pad(width) - pad(stroke_width(d))
    } else {
        0.0
    };
    if let Some(rgb) = rgb {
        d.set("C", pdf_nums(&unit(rgb)));
    }
    if sub == b"FreeText" && (rgb.is_some() || font_size_pt.is_some() || border.is_some()) {
        let c: [f32; 3] = dict_floats(d, b"C").try_into().unwrap_or([0.0; 3]);
        let size = font_size_pt.map_or_else(|| font_size(d), |s| s.clamp(4.0, 200.0));
        let stroke = border.map_or_else(|| free_text_border(d), |b| b.map(unit));
        d.set("DA", Object::string_literal(free_text_da(c, size, stroke)));
        if stroke.is_some() {
            set_stroke_width(d, width);
        }
    }
    if matches!(sub, b"Square" | b"Circle") {
        match fill {
            Some(Some(f)) => d.set("IC", pdf_nums(&unit(f))),
            Some(None) => {
                d.remove(b"IC");
            }
            None => {}
        }
    }
    d.set("CA", opacity);
    if stroked {
        let [x0, y0, x1, y1] = dict_rect(d, b"Rect").ok_or_else(|| bad("rect"))?;
        d.set(
            "Rect",
            pdf_nums(&[x0 - delta, y0 - delta, x1 + delta, y1 + delta]),
        );
        set_stroke_width(d, width);
    }
    Ok(())
}

/// REQ-FRM-100
/// Sets color, opacity, for free text also the font size `font_size_pt` and the border color `border`, and for shapes also stroke width and fill of the topmost annotation under `(u, v)`. `rgb` `None` keeps the color. `fill` `None` keeps the fill, `Some(None)` removes the fill of a Square or Circle, `Some(Some(c))` sets it. `border` works the same for the border of a free text, which `width` sizes. Returns `None` if no supported annotation is hit.
#[allow(clippy::too_many_arguments)]
pub fn restyle_at(
    bytes: &[u8],
    page: u32,
    u: f32,
    v: f32,
    rgb: Option<[u8; 3]>,
    fill: Option<Option<[u8; 3]>>,
    width: f32,
    opacity: f32,
    font_size_pt: Option<f32>,
    border: Option<Option<[u8; 3]>>,
) -> Result<Option<Vec<u8>>> {
    let (mut doc, pid) = open_page(bytes, page)?;
    let (x, y) = geometry(&doc, pid)?.map(u, v);
    let annots = annots_of(&doc, pid)?;
    let Some(hit) = hit_annot(&doc, &annots, x, y) else {
        return Ok(None);
    };
    let Object::Reference(id) = annots[hit] else {
        return Err(bad("direct annotation"));
    };
    let mut d = doc.get_dictionary(id).map_err(bad)?.clone();
    let sub = d
        .get(b"Subtype")
        .and_then(Object::as_name)
        .map_err(bad)?
        .to_vec();
    if !WRITTEN.contains(&sub.as_slice()) {
        return Ok(None);
    }
    apply_restyle(
        &mut d,
        &sub,
        rgb,
        fill,
        width,
        opacity,
        font_size_pt,
        border,
    )?;
    let old_matrix = old_ap_matrix(&doc, &d);
    replace_appearance(&mut doc, &mut d, old_matrix)?;
    touch(&mut d);
    *doc.get_dictionary_mut(id).map_err(bad)? = d;
    Ok(Some(save_doc(doc)?))
}

#[cfg(test)]
#[path = "annots_test.rs"]
mod tests;
