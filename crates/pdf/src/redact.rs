use annowltate_domain::{DomainError, Result};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::f32::consts::SQRT_2;
use std::rc::Rc;

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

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
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    let page_id = *doc
        .get_pages()
        .get(&(page.saturating_add(1)))
        .ok_or(DomainError::PageOutOfRange)?;
    let Some(frame) = page_frame(&doc, page_id) else {
        return Ok(None);
    };
    let marks: Vec<[f32; 4]> = rects.iter().map(|r| to_user(frame, *r)).collect();
    let Ok(bytes) = doc.get_page_content_with_limit(page_id, MAX_CONTENT) else {
        return Ok(None);
    };
    let budget = Cell::new(MAX_CONTENT.saturating_sub(bytes.len()));
    let Ok(content) = Content::decode_strict(&bytes) else {
        return Ok(None);
    };
    let resources = page_resources(&doc, page_id);
    let walker = Walker::new(&doc, resources, marks.clone(), fill, &budget);
    let Some((mut ops, images)) = walker.run(&content.operations) else {
        return Ok(None);
    };
    if !images.is_empty() {
        let mut res = merged_resources(&doc, page_id);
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
        doc.get_dictionary_mut(page_id)
            .map_err(bad)?
            .set("Resources", res);
    }
    ops.extend(paint(&marks, fill));
    drop_annots(&mut doc, page_id, |d| {
        d.and_then(annot_rect).is_none_or(|r| hits(r, &marks))
    })?;
    let mut stream = Stream::new(
        dictionary! {},
        Content { operations: ops }.encode().map_err(bad)?,
    );
    let _ = stream.compress();
    let contents = doc.add_object(stream);
    let page_dict = doc.get_dictionary_mut(page_id).map_err(bad)?;
    page_dict.set("Contents", contents);
    page_dict.remove(b"Thumb");
    drop_structure(&mut doc)?;
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(Some(out))
}

/// Removes JavaScript, embedded files, XMP metadata, document info and attachments from a document.
pub fn sanitize(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    for page_id in doc.get_pages().into_values().collect::<Vec<_>>() {
        drop_annots(&mut doc, page_id, |d| {
            d.and_then(|d| d.get(b"Subtype").ok())
                .and_then(|o| o.as_name().ok())
                .is_some_and(|n| n == b"FileAttachment")
        })?;
    }
    doc.trailer.remove(b"Info");
    for obj in doc.objects.values_mut() {
        match obj {
            Object::Dictionary(d) => strip_keys(d),
            Object::Stream(s) => strip_keys(&mut s.dict),
            _ => {}
        }
    }
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}

const SANITIZED_KEYS: [&[u8]; 7] = [
    b"AA",
    b"OpenAction",
    b"Metadata",
    b"AF",
    b"JS",
    b"JavaScript",
    b"EmbeddedFiles",
];

fn strip_keys(d: &mut Dictionary) {
    for key in SANITIZED_KEYS {
        d.remove(key);
    }
    if let Ok(Object::Dictionary(names)) = d.get_mut(b"Names") {
        for key in SANITIZED_KEYS {
            names.remove(key);
        }
    }
}

type Matrix = [f32; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
const UNIT: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const MAX_DEPTH: usize = 16;
pub(crate) const MAX_CONTENT: usize = 16 << 20;
const IMAGE_KEYS: [&[u8]; 12] = [
    b"Type",
    b"Subtype",
    b"Width",
    b"Height",
    b"ColorSpace",
    b"BitsPerComponent",
    b"Filter",
    b"Length",
    b"Interpolate",
    b"Intent",
    b"Name",
    b"StructParent",
];

type Images = HashMap<Vec<u8>, (Dictionary, Vec<u8>)>;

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

fn num(o: &Object) -> Option<f32> {
    match o {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

fn nums<const N: usize>(items: &[Object]) -> Option<[f32; N]> {
    if items.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, o) in out.iter_mut().zip(items) {
        *slot = num(o)?;
    }
    Some(out)
}

fn inherited<'a>(doc: &'a Document, mut dict: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    for _ in 0..64 {
        if let Ok(o) = dict.get(key) {
            return doc.dereference(o).ok().map(|(_, o)| o);
        }
        dict = doc
            .get_dictionary(dict.get(b"Parent").ok()?.as_reference().ok()?)
            .ok()?;
    }
    None
}

fn field<'a>(doc: &'a Document, d: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    doc.dereference(d.get(key).ok()?).ok().map(|(_, o)| o)
}

fn page_resources(doc: &Document, page: ObjectId) -> Vec<&Dictionary> {
    doc.get_page_resources(page)
        .map(|(direct, ids)| {
            direct
                .into_iter()
                .chain(ids.iter().filter_map(|id| doc.get_dictionary(*id).ok()))
                .collect()
        })
        .unwrap_or_default()
}

fn merged_resources(doc: &Document, page: ObjectId) -> Dictionary {
    let mut res = Dictionary::new();
    for d in page_resources(doc, page) {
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
    let rotate = inherited(doc, dict, b"Rotate").map_or(Some(0.0), num)?;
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

fn annot_rect(d: &Dictionary) -> Option<[f32; 4]> {
    Some(normalized(nums::<4>(
        d.get(b"Rect").ok()?.as_array().ok()?,
    )?))
}

fn page_annots(doc: &Document, page: ObjectId) -> Vec<Object> {
    doc.get_dictionary(page)
        .ok()
        .and_then(|p| field(doc, p, b"Annots"))
        .and_then(|o| o.as_array().ok())
        .cloned()
        .unwrap_or_default()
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

type Shaped = (Font, [f32; 2]);

enum Font {
    Simple {
        first: u32,
        widths: Vec<f32>,
        missing: Option<f32>,
    },
    Cid {
        widths: HashMap<u32, f32>,
        dw: f32,
    },
}

impl Font {
    /// Splits a shown string into `(bytes, single_byte, width in 1/1000 em)` per glyph.
    fn glyphs(&self, bytes: &[u8]) -> Option<Vec<(Vec<u8>, bool, f32)>> {
        match self {
            Font::Simple {
                first,
                widths,
                missing,
            } => bytes
                .iter()
                .map(|&b| {
                    let w = u32::from(b)
                        .checked_sub(*first)
                        .and_then(|i| widths.get(i as usize))
                        .copied()
                        .or(*missing)?;
                    Some((vec![b], true, w))
                })
                .collect(),
            Font::Cid { widths, dw } => {
                if !bytes.len().is_multiple_of(2) {
                    return None;
                }
                Some(
                    bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| {
                            let code = u32::from(u16::from_be_bytes([c[0], c[1]]));
                            (c.to_vec(), false, widths.get(&code).copied().unwrap_or(*dw))
                        })
                        .collect(),
                )
            }
        }
    }
}

fn extent(doc: &Document, font: &Dictionary) -> [f32; 2] {
    field(doc, font, b"FontDescriptor")
        .and_then(|d| d.as_dict().ok())
        .and_then(|d| field(doc, d, b"FontBBox"))
        .and_then(|o| nums::<4>(o.as_array().ok()?))
        .map_or([-0.3, 1.0], |[_, y0, _, y1]| {
            [
                (y0.min(y1) / 1000.0).min(-0.3),
                (y0.max(y1) / 1000.0).max(1.0),
            ]
        })
}

fn load_font(doc: &Document, dict: &Dictionary) -> Option<Shaped> {
    match dict.get(b"Subtype").ok()?.as_name().ok()? {
        b"Type1" | b"TrueType" | b"MMType1" => {
            let mut widths = field(doc, dict, b"Widths")?
                .as_array()
                .ok()?
                .iter()
                .map(num)
                .collect::<Option<Vec<f32>>>()?;
            let first = field(doc, dict, b"FirstChar").and_then(num).unwrap_or(0.0) as u32;
            let last = field(doc, dict, b"LastChar").and_then(num).unwrap_or(0.0) as u32;
            widths.truncate((last + 1).saturating_sub(first) as usize);
            let missing = field(doc, dict, b"FontDescriptor")
                .and_then(|d| d.as_dict().ok())
                .and_then(|d| field(doc, d, b"MissingWidth"))
                .and_then(num);
            Some((
                Font::Simple {
                    first,
                    widths,
                    missing,
                },
                extent(doc, dict),
            ))
        }
        b"Type0" => {
            if field(doc, dict, b"Encoding")?.as_name().ok()? != b"Identity-H" {
                return None;
            }
            let descendant = field(doc, dict, b"DescendantFonts")?
                .as_array()
                .ok()?
                .first()?;
            let cid = doc.dereference(descendant).ok()?.1.as_dict().ok()?;
            let dw = field(doc, cid, b"DW").and_then(num).unwrap_or(1000.0);
            let widths = cid_widths(doc, field(doc, cid, b"W")?)?;
            Some((Font::Cid { widths, dw }, extent(doc, cid)))
        }
        _ => None,
    }
}

fn cid_widths(doc: &Document, w: &Object) -> Option<HashMap<u32, f32>> {
    let items = w.as_array().ok()?;
    let mut out = HashMap::new();
    let mut i = 0;
    while i < items.len() {
        let first = num(&items[i])? as u32;
        let next = doc.dereference(items.get(i + 1)?).ok()?.1;
        if let Ok(list) = next.as_array() {
            for (k, width) in list.iter().enumerate() {
                out.insert(first.checked_add(k as u32)?, num(width)?);
            }
            i += 2;
        } else {
            let last = num(next)? as u32;
            let width = num(items.get(i + 2)?)?;
            if last < first || last - first > 65_535 {
                return None;
            }
            out.extend((first..=last).map(|c| (c, width)));
            i += 3;
        }
    }
    Some(out)
}

#[derive(Clone)]
struct Gs {
    ctm: Matrix,
    font: Vec<u8>,
    fs: f32,
    tc: f32,
    tw: f32,
    th: f32,
    tl: f32,
    ts: f32,
    tr: i64,
    pattern: [bool; 2],
    smask: bool,
    lw: f32,
    ml: f32,
    lj: f32,
}

struct Walker<'a> {
    doc: &'a Document,
    resources: Vec<&'a Dictionary>,
    budget: &'a Cell<usize>,
    depth: usize,
    marks: Vec<[f32; 4]>,
    fill: [u8; 3],
    fonts: HashMap<Vec<u8>, Option<Rc<Shaped>>>,
    gs: Gs,
    stack: Vec<Gs>,
    tm: Matrix,
    tlm: Matrix,
    pending: Vec<Operation>,
    path: Option<[f32; 4]>,
    clip: bool,
    out: Vec<Operation>,
    marked: Vec<bool>,
    images: Images,
    text: bool,
}

fn string(bytes: Vec<u8>) -> Object {
    Object::String(bytes, StringFormat::Literal)
}

impl<'a> Walker<'a> {
    fn new(
        doc: &'a Document,
        resources: Vec<&'a Dictionary>,
        marks: Vec<[f32; 4]>,
        fill: [u8; 3],
        budget: &'a Cell<usize>,
    ) -> Self {
        Walker {
            doc,
            resources,
            budget,
            depth: 0,
            marks,
            fill,
            fonts: HashMap::new(),
            gs: Gs {
                ctm: IDENTITY,
                font: Vec::new(),
                fs: 0.0,
                tc: 0.0,
                tw: 0.0,
                th: 1.0,
                tl: 0.0,
                ts: 0.0,
                tr: 0,
                pattern: [false; 2],
                smask: false,
                lw: 1.0,
                ml: 10.0,
                lj: 0.0,
            },
            stack: Vec::new(),
            tm: IDENTITY,
            tlm: IDENTITY,
            pending: Vec::new(),
            path: None,
            clip: false,
            out: Vec::new(),
            marked: Vec::new(),
            images: HashMap::new(),
            text: false,
        }
    }

    fn run(mut self, ops: &[Operation]) -> Option<(Vec<Operation>, Images)> {
        self.out.push(Operation::new("q", vec![]));
        for op in ops {
            self.step(op)?;
        }
        self.flush()?;
        if self.text {
            self.out.push(Operation::new("ET", vec![]));
        }
        for _ in 0..=self.stack.len() {
            self.out.push(Operation::new("Q", vec![]));
        }
        Some((self.out, self.images))
    }

    fn flush(&mut self) -> Option<()> {
        if self.path.is_some_and(|b| hits(b, &self.marks)) {
            return None;
        }
        self.out.append(&mut self.pending);
        self.path = None;
        self.clip = false;
        Some(())
    }

    fn step(&mut self, op: &Operation) -> Option<()> {
        let args = op.operands.as_slice();
        let name = op.operator.as_str();
        if matches!(
            name,
            "m" | "l"
                | "c"
                | "v"
                | "y"
                | "re"
                | "h"
                | "W"
                | "W*"
                | "n"
                | "f"
                | "F"
                | "f*"
                | "S"
                | "s"
                | "B"
                | "B*"
                | "b"
                | "b*"
        ) {
            return self.path_op(op);
        }
        self.flush()?;
        match name {
            "q" => self.stack.push(self.gs.clone()),
            "Q" => match self.stack.pop() {
                Some(gs) => self.gs = gs,
                None => return Some(()),
            },
            "cm" => {
                let m = nums::<6>(args)?;
                self.gs.ctm = mul(m, self.gs.ctm);
            }
            "BT" => {
                self.text = true;
                self.tm = IDENTITY;
                self.tlm = IDENTITY;
            }
            "ET" => self.text = false,
            "Tc" => self.gs.tc = nums::<1>(args)?[0],
            "Tw" => self.gs.tw = nums::<1>(args)?[0],
            "Tz" => self.gs.th = nums::<1>(args)?[0] / 100.0,
            "TL" => self.gs.tl = nums::<1>(args)?[0],
            "Ts" => self.gs.ts = nums::<1>(args)?[0],
            "Tr" => self.gs.tr = args.first()?.as_i64().ok()?,
            "Tf" => {
                self.gs.font = args.first()?.as_name().ok()?.to_vec();
                self.gs.fs = nums::<1>(args.get(1..)?)?[0];
            }
            "Td" => {
                let [x, y] = nums::<2>(args)?;
                self.move_line(x, y);
            }
            "TD" => {
                let [x, y] = nums::<2>(args)?;
                self.gs.tl = -y;
                self.move_line(x, y);
            }
            "T*" => self.newline(),
            "Tm" => {
                self.tlm = nums::<6>(args)?;
                self.tm = self.tlm;
            }
            "Tj" => {
                let (items, hit) = self.show(args.first()?.as_str().ok()?)?;
                if hit {
                    self.push_tj(items);
                } else {
                    self.out.push(op.clone());
                }
                return Some(());
            }
            "TJ" => return self.tj(op),
            "'" => {
                self.newline();
                let (items, hit) = self.show(args.first()?.as_str().ok()?)?;
                if hit {
                    self.out.push(Operation::new("T*", vec![]));
                    self.push_tj(items);
                } else {
                    self.out.push(op.clone());
                }
                return Some(());
            }
            "\"" => {
                let [aw, ac] = nums::<2>(args)?;
                self.gs.tw = aw;
                self.gs.tc = ac;
                self.newline();
                let (items, hit) = self.show(args.get(2)?.as_str().ok()?)?;
                if hit {
                    self.out.push(Operation::new("Tw", vec![Object::Real(aw)]));
                    self.out.push(Operation::new("Tc", vec![Object::Real(ac)]));
                    self.out.push(Operation::new("T*", vec![]));
                    self.push_tj(items);
                } else {
                    self.out.push(op.clone());
                }
                return Some(());
            }
            "Do" => self.xobject(args.first()?.as_name().ok()?)?,
            "BI" => {
                if hits(bbox(self.gs.ctm, UNIT), &self.marks) {
                    return None;
                }
            }
            "sh" => {
                if !self.marks.is_empty() {
                    return None;
                }
            }
            "scn" => self.gs.pattern[0] = matches!(args.last(), Some(Object::Name(_))),
            "SCN" => self.gs.pattern[1] = matches!(args.last(), Some(Object::Name(_))),
            "cs" | "sc" | "g" | "rg" | "k" => self.gs.pattern[0] = false,
            "CS" | "SC" | "G" | "RG" | "K" => self.gs.pattern[1] = false,
            "w" => self.gs.lw = nums::<1>(args)?[0],
            "M" => self.gs.ml = nums::<1>(args)?[0],
            "j" => self.gs.lj = nums::<1>(args)?[0],
            "gs" => self.ext_gstate(args.first()?.as_name().ok()?)?,
            "BMC" => self.marked.push(false),
            "BDC" => {
                let alternate = self.alternate(args.get(1)?);
                self.marked.push(alternate);
            }
            "EMC" => {
                self.marked.pop();
            }
            _ => {}
        }
        self.out.push(op.clone());
        Some(())
    }

    fn path_op(&mut self, op: &Operation) -> Option<()> {
        let args = op.operands.as_slice();
        let ctm = self.gs.ctm;
        match op.operator.as_str() {
            "W" | "W*" => {
                self.clip = true;
                self.pending.push(op.clone());
            }
            paint @ ("n" | "f" | "F" | "f*" | "S" | "s" | "B" | "B*" | "b" | "b*") => {
                if matches!(paint, "S" | "s" | "B" | "B*" | "b" | "b*") {
                    self.path = self.path.map(|b| self.stroke(b));
                }
                if self.path.is_some_and(|b| hits(b, &self.marks)) {
                    if self.clip || self.locked() {
                        return None;
                    }
                    self.pending.clear();
                    self.out.push(Operation::new("n", vec![]));
                } else {
                    self.out.append(&mut self.pending);
                    self.out.push(op.clone());
                }
                self.path = None;
                self.clip = false;
            }
            "h" => self.pending.push(op.clone()),
            "re" => {
                let [x, y, w, h] = nums::<4>(args)?;
                self.path = union(self.path, bbox(ctm, [x, y, x + w, y + h]));
                self.pending.push(op.clone());
            }
            _ => {
                let coords = args.iter().map(num).collect::<Option<Vec<f32>>>()?;
                for p in coords.as_chunks::<2>().0 {
                    self.path = union(self.path, bbox(ctm, [p[0], p[1], p[0], p[1]]));
                }
                self.pending.push(op.clone());
            }
        }
        Some(())
    }

    fn stroke(&self, b: [f32; 4]) -> [f32; 4] {
        let [a, bb, c, d, _, _] = self.gs.ctm;
        let join = if self.gs.lj == 0.0 {
            self.gs.ml.max(SQRT_2)
        } else {
            SQRT_2
        };
        let r = self.gs.lw.abs() / 2.0 * join;
        let dx = r * a.hypot(c);
        let dy = r * bb.hypot(d);
        [b[0] - dx, b[1] - dy, b[2] + dx, b[3] + dy]
    }

    fn move_line(&mut self, x: f32, y: f32) {
        self.tlm = mul(shift(x, y), self.tlm);
        self.tm = self.tlm;
    }

    fn newline(&mut self) {
        let ty = -self.gs.tl;
        self.move_line(0.0, ty);
    }

    fn push_tj(&mut self, items: Vec<Object>) {
        self.out
            .push(Operation::new("TJ", vec![Object::Array(items)]));
    }

    fn tj(&mut self, op: &Operation) -> Option<()> {
        let Object::Array(parts) = op.operands.first()? else {
            return None;
        };
        let (fs, th) = (self.gs.fs, self.gs.th);
        let mut items = Vec::new();
        let mut hit = false;
        for part in parts {
            if let Object::String(s, _) = part {
                let (piece, h) = self.show(s)?;
                hit |= h;
                items.extend(piece);
            } else {
                let n = num(part)?;
                self.tm = mul(shift(-n / 1000.0 * fs * th, 0.0), self.tm);
                items.push(part.clone());
            }
        }
        if hit {
            self.push_tj(items);
        } else {
            self.out.push(op.clone());
        }
        Some(())
    }

    /// Advances the text matrix past `bytes`. Returns replacement TJ items and whether a glyph was removed.
    fn show(&mut self, bytes: &[u8]) -> Option<(Vec<Object>, bool)> {
        let font = self.font()?;
        let (fs, tc, tw, th, ts, tr, ctm) = (
            self.gs.fs,
            self.gs.tc,
            self.gs.tw,
            self.gs.th,
            self.gs.ts,
            self.gs.tr,
            self.gs.ctm,
        );
        if fs.abs() < f32::EPSILON {
            return None;
        }
        let mut items = Vec::new();
        let mut kept = Vec::new();
        let mut hit = false;
        let [low, high] = font.1;
        for (raw, single, w) in font.0.glyphs(bytes)? {
            let spacing = if single && raw[0] == 32 { tw } else { 0.0 };
            let glyph = bbox(
                mul(mul([fs * th, 0.0, 0.0, fs, 0.0, ts], self.tm), ctm),
                [0.0, low, w / 1000.0, high],
            );
            if hits(glyph, &self.marks) {
                if tr >= 4 || self.locked() {
                    return None;
                }
                hit = true;
                if !kept.is_empty() {
                    items.push(string(std::mem::take(&mut kept)));
                }
                items.push(Object::Real(-(w + 1000.0 * (tc + spacing) / fs)));
            } else {
                kept.extend(raw);
            }
            self.tm = mul(shift((w / 1000.0 * fs + tc + spacing) * th, 0.0), self.tm);
        }
        if !kept.is_empty() {
            items.push(string(kept));
        }
        Some((items, hit))
    }

    fn font(&mut self) -> Option<Rc<Shaped>> {
        let name = self.gs.font.clone();
        if let Some(font) = self.fonts.get(&name) {
            return font.clone();
        }
        let doc = self.doc;
        let loaded = self
            .resource(b"Font", &name)
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_dict().ok())
            .and_then(|d| load_font(doc, d))
            .map(Rc::new);
        self.fonts.insert(name, loaded.clone());
        loaded
    }

    fn xobject(&mut self, name: &[u8]) -> Option<()> {
        let doc = self.doc;
        let Object::Stream(stream) = self
            .resource(b"XObject", name)
            .and_then(|o| doc.dereference(o).ok())
            .map(|(_, o)| o)?
        else {
            return None;
        };
        match stream.dict.get(b"Subtype").ok()?.as_name().ok()? {
            b"Image" => self.image(name, stream),
            b"Form" => self.form(stream),
            _ => None,
        }
    }

    fn image(&mut self, name: &[u8], stream: &Stream) -> Option<()> {
        if !hits(bbox(self.gs.ctm, UNIT), &self.marks) {
            return Some(());
        }
        if self.locked() {
            return None;
        }
        let doc = self.doc;
        let dict = &stream.dict;
        if dict
            .iter()
            .any(|(k, _)| !IMAGE_KEYS.contains(&k.as_slice()))
        {
            return None;
        }
        let int = |key: &[u8]| usize::try_from(field(doc, dict, key)?.as_i64().ok()?).ok();
        let (w, h) = (int(b"Width")?, int(b"Height")?);
        let n = match field(doc, dict, b"ColorSpace")?.as_name().ok()? {
            b"DeviceGray" => 1,
            b"DeviceRGB" => 3,
            b"DeviceCMYK" => 4,
            _ => return None,
        };
        if int(b"BitsPerComponent")? != 8 {
            return None;
        }
        match field(doc, dict, b"Filter") {
            None => {}
            Some(Object::Name(f)) if f == b"FlateDecode" => {}
            Some(Object::Array(a)) if matches!(a.as_slice(), [Object::Name(f)] if f == b"FlateDecode") =>
                {}
            _ => return None,
        }
        let len = w.checked_mul(h)?.checked_mul(n)?;
        let inv = invert(self.gs.ctm)?;
        if !self.images.contains_key(name) {
            let mut data = self.content(stream)?;
            if data.len() < len {
                return None;
            }
            data.truncate(len);
            self.images.insert(name.to_vec(), (dict.clone(), data));
        }
        let data = &mut self.images.get_mut(name)?.1;
        let pixel = fill_pixel(self.fill, n);
        for m in &self.marks {
            let [u0, v0, u1, v1] = bbox(inv, *m);
            for y in span(1.0 - v1, 1.0 - v0, h) {
                for x in span(u0, u1, w) {
                    let px = &mut data[(y * w + x) * n..][..n];
                    px.copy_from_slice(&pixel);
                }
            }
        }
        Some(())
    }

    fn form(&self, stream: &'a Stream) -> Option<()> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        let doc = self.doc;
        let m = field(doc, &stream.dict, b"Matrix")
            .and_then(|o| o.as_array().ok())
            .and_then(|a| nums::<6>(a))
            .unwrap_or(IDENTITY);
        let resources = field(doc, &stream.dict, b"Resources")
            .and_then(|o| o.as_dict().ok())
            .map_or_else(|| self.resources.clone(), |d| vec![d]);
        let content = Content::decode_strict(&self.content(stream)?).ok()?;
        let mut inner = Walker::new(doc, resources, self.marks.clone(), self.fill, self.budget);
        inner.gs = Gs {
            ctm: mul(m, self.gs.ctm),
            ..self.gs.clone()
        };
        inner.depth = self.depth + 1;
        inner.run(&content.operations).map(|_| ())
    }

    fn content(&self, stream: &Stream) -> Option<Vec<u8>> {
        let data = stream
            .get_plain_content_with_limit(self.budget.get())
            .ok()?;
        self.budget
            .set(self.budget.get().saturating_sub(data.len()));
        Some(data)
    }

    fn locked(&self) -> bool {
        self.depth > 0
            || self.gs.smask
            || self.gs.pattern.contains(&true)
            || self.marked.contains(&true)
    }

    fn resource(&self, category: &[u8], name: &[u8]) -> Option<&'a Object> {
        let doc = self.doc;
        self.resources.iter().find_map(|res| {
            let cat = field(doc, res, category)?.as_dict().ok()?;
            cat.get(name).ok()
        })
    }

    fn alternate(&self, props: &Object) -> bool {
        let doc = self.doc;
        let dict = match props {
            Object::Name(name) => self
                .resource(b"Properties", name)
                .and_then(|o| doc.dereference(o).ok())
                .and_then(|(_, o)| o.as_dict().ok()),
            other => other.as_dict().ok(),
        };
        dict.is_none_or(|d| [&b"ActualText"[..], b"Alt", b"E"].iter().any(|k| d.has(k)))
    }

    fn ext_gstate(&mut self, name: &[u8]) -> Option<()> {
        let doc = self.doc;
        let dict = self
            .resource(b"ExtGState", name)
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_dict().ok())?;
        if dict.has(b"Font") {
            return None;
        }
        for (key, value) in [
            (&b"LW"[..], &mut self.gs.lw),
            (b"ML", &mut self.gs.ml),
            (b"LJ", &mut self.gs.lj),
        ] {
            if let Some(o) = field(doc, dict, key) {
                *value = num(o)?;
            }
        }
        match field(doc, dict, b"SMask") {
            None => {}
            Some(Object::Name(n)) if n == b"None" => self.gs.smask = false,
            Some(mask) => {
                let g = field(doc, mask.as_dict().ok()?, b"G")?.as_stream().ok()?;
                self.form(g)?;
                self.gs.smask = true;
            }
        }
        Some(())
    }
}

/// REQ-PGE-280 Paints filled boxes into an RGBA bitmap. Rects are `[x, y, w, h]` in points, scaled by `scale`.
pub fn burn(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    scale: f32,
    rects: &[[f32; 4]],
    fill: [u8; 3],
) {
    for r in rects {
        let x0 = ((r[0] * scale).floor().max(0.0) as u32).min(width);
        let y0 = ((r[1] * scale).floor().max(0.0) as u32).min(height);
        let x1 = (((r[0] + r[2]) * scale).ceil().max(0.0) as u32).min(width);
        let y1 = (((r[1] + r[3]) * scale).ceil().max(0.0) as u32).min(height);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[fill[0], fill[1], fill[2], 255]);
            }
        }
    }
}

/// Replaces a page with an image of itself, so everything under a burned box is gone for good.
/// The page loses its text layer, links and annotations. `rgba` is the page as displayed.
pub fn flatten_page(
    bytes: &[u8],
    page: u32,
    rgba: &[u8],
    width: u32,
    height: u32,
    scale: f32,
) -> Result<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
        return Err(bad("bitmap size"));
    }
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    let page_id = *doc
        .get_pages()
        .get(&(page.saturating_add(1)))
        .ok_or(DomainError::PageOutOfRange)?;
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut image = Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image",
            "Width" => i64::from(width), "Height" => i64::from(height),
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        },
        rgb,
    );
    let _ = image.compress();
    let image_id = doc.add_object(image);
    let page_annots: Vec<ObjectId> = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Annots").ok())
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_array().ok())
        .into_iter()
        .flatten()
        .filter_map(|o| o.as_reference().ok())
        .collect();
    let (w, h) = (width as f32 / scale, height as f32 / scale);
    let contents = doc.add_object(Stream::new(
        dictionary! {},
        format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q").into_bytes(),
    ));
    let d = doc.get_dictionary_mut(page_id).map_err(bad)?;
    for key in [
        "CropBox", "BleedBox", "TrimBox", "ArtBox", "Rotate", "Annots", "AA", "Thumb", "B",
    ] {
        d.remove(key.as_bytes());
    }
    d.set("MediaBox", vec![0.into(), 0.into(), w.into(), h.into()]);
    d.set("Contents", contents);
    d.set(
        "Resources",
        dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
    );
    unlink_annots(&mut doc, &page_annots);
    drop_structure(&mut doc)?;
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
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
    crate::pages::purge(doc, annots.iter().copied().collect(), &HashSet::new());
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
    use crate::PdfiumEngine;
    use annowltate_domain::{DocId, PdfEngine};
    use lopdf::Object;

    const MARK: [f32; 4] = [10.0, 10.0, 180.0, 40.0];
    const MARK_TLBR: [f32; 4] = [10.0, 10.0, 190.0, 50.0];
    const KEEP_TLBR: [f32; 4] = [0.0, 55.0, 200.0, 100.0];
    const BLACK: [u8; 3] = [0, 0, 0];

    fn engine() -> PdfiumEngine {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap()
    }

    fn page_content(bytes: &[u8]) -> String {
        let doc = Document::load_mem(bytes).unwrap();
        let page = doc.get_pages()[&1];
        String::from_utf8_lossy(&doc.get_page_content(page)).into_owned()
    }

    fn raw_leaks(bytes: &[u8]) -> bool {
        needles()
            .iter()
            .any(|n| bytes.windows(n.len()).any(|w| w == n.as_slice()))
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

    /// REQ-PGE-250: glyphs under a mark leave the saved bytes and the pdfium text; other glyphs stay.
    #[test]
    fn exact_removal_drops_glyphs_under_the_mark() {
        let src = page_pdf(
            &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj 0 -40 Td (keep me) Tj ET"),
            true,
            false,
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

    fn rgb_image(width: i64, height: i64) -> Dictionary {
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => width, "Height" => height,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        }
    }

    /// REQ-PGE-280: a mark is painted with the fill color, so a red fill renders red under the mark.
    #[test]
    fn exact_removal_paints_marks_with_the_fill_color() {
        let src = page_pdf(
            &format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET"),
            true,
            false,
        );
        let out = remove_under_marks(&src, 0, &[MARK], [255, 0, 0])
            .unwrap()
            .expect("exact removal");
        let e = engine();
        e.open(DocId(86), 1, "t", out.into()).unwrap();
        let page = e.render(DocId(86), 0, 1.0).unwrap();
        let i = ((30 * page.width + 100) * 4) as usize;
        assert!(page.rgba[i] > 200 && page.rgba[i + 1] < 32 && page.rgba[i + 2] < 32);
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

    fn secret_form(subtype: &str) -> Dictionary {
        dictionary! {
            "Type" => subtype, "BBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
            "Subtype" => "Form", "PatternType" => 1, "PaintType" => 1, "TilingType" => 1,
            "XStep" => 200, "YStep" => 100,
        }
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
                let font = dictionary! {
                    "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
                    "FirstChar" => 32, "LastChar" => 126, "Widths" => vec![556.into(); 95],
                };
                form.set(
                    "Resources",
                    dictionary! { "Font" => dictionary! { "F1" => font } },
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

    const RIGHT: [f32; 4] = [100.0, 10.0, 95.0, 40.0];
    const PAGE_TLBR: [f32; 4] = [0.0, 0.0, 200.0, 100.0];

    fn text(bytes: &[u8], tlbr: [f32; 4]) -> String {
        let e = engine();
        e.open(DocId(82), 1, "t", bytes.to_vec().into()).unwrap();
        e.text_in(DocId(82), 0, tlbr).unwrap()
    }

    fn edited(content: &str, edit: impl FnOnce(&mut Document, ObjectId)) -> Vec<u8> {
        let mut doc = Document::load_mem(&page_pdf(content, true, false)).unwrap();
        let page = doc.get_pages()[&1];
        edit(&mut doc, page);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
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

    /// REQ-PGE-250: lines placed by TL, TD, T*, ' and " are tracked, so the secret goes and the last line stays.
    #[test]
    fn exact_removal_follows_line_operators() {
        let src = page_pdf(
            &format!(
                "BT /F1 8 Tf 10 TL 20 84 Td ({SECRET}) Tj ({SECRET}) ' 0 -12 TD ({SECRET}) Tj \
                 1 0 ({SECRET}) \" 26 TL (keep me) ' ET"
            ),
            true,
            false,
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
            false,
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
            false,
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
            false,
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
            false,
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

    fn boxed(content: &str, key: &str, rect: [i64; 4]) -> Vec<u8> {
        edited(content, |doc, page| {
            doc.get_dictionary_mut(page)
                .unwrap()
                .set(key, rect.map(Object::from).to_vec());
        })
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
            false,
        );
        assert_redacted(&plain, MARK, MARK_TLBR);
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

    /// REQ-PGE-310: a glyph without a known width falls back to raster, because later glyph positions are unknown.
    #[test]
    fn glyph_without_width_falls_back_to_raster() {
        let shown = format!("BT /F1 24 Tf 20 60 Td (\\310{SECRET}) Tj ET");
        let outside = page_pdf(&shown, true, false);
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

    /// REQ-PGE-280: the mark is painted in page space, whatever matrix, clip or text object the page leaves open.
    #[test]
    fn mark_paint_ignores_state_left_open_by_the_page() {
        let src = page_pdf(
            &format!(
                "Q q 0.5 0 0 0.5 0 0 cm 0 0 60 60 re W n BT /F1 48 Tf 40 120 Td ({SECRET}) Tj"
            ),
            true,
            false,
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

    /// REQ-PGE-300: sanitize removes document info, XMP, scripts, and embedded files.
    #[test]
    fn sanitize_removes_metadata_scripts_and_attachments() {
        let base = page_pdf("BT /F1 24 Tf 20 20 Td (keep me) Tj ET", true, false);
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
        let file = doc.add_object(
            dictionary! { "Type" => "Filespec", "F" => Object::string_literal(SECRET) },
        );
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

    const SECRET: &str = "SECRET-4711";

    fn needles() -> Vec<Vec<u8>> {
        let hex: String = SECRET.bytes().map(|b| format!("{b:02X}")).collect();
        let utf16: Vec<u8> = SECRET.encode_utf16().flat_map(u16::to_be_bytes).collect();
        vec![SECRET.as_bytes().to_vec(), hex.into_bytes(), utf16]
    }

    fn secret_page(field: bool) -> Vec<u8> {
        let mut doc = Document::with_version("1.7");
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let mut content = Stream::new(
            dictionary! {},
            format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET").into_bytes(),
        );
        let _ = content.compress();
        let contents = doc.add_object(content);
        let pages = doc.new_object_id();
        let page = doc.new_object_id();
        let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages };
        let mut page_dict = dictionary! {
            "Type" => "Page", "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
            "Contents" => contents,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        };
        if field {
            let widget = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal("f"),
                "V" => Object::string_literal(SECRET), "Rect" => vec![10.into(), 10.into(), 190.into(), 40.into()],
                "P" => page,
            });
            page_dict.set("Annots", vec![widget.into()]);
            catalog.set("AcroForm", dictionary! { "Fields" => vec![widget.into()] });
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

    fn leaks(bytes: &[u8]) -> bool {
        let mut doc = Document::load_mem(bytes).unwrap();
        doc.decompress();
        let mut raw = Vec::new();
        doc.save_to(&mut raw).unwrap();
        needles()
            .iter()
            .any(|n| raw.windows(n.len()).any(|w| w == n.as_slice()))
    }

    /// REQ-PGE-250, REQ-PGE-290: the saved bytes hold no text under the mark.
    fn flatten_fixture(src: &[u8]) -> Vec<u8> {
        let (w, h) = (200, 100);
        let rgba = vec![255u8; (w * h * 4) as usize];
        flatten_page(src, 0, &rgba, w, h, 1.0).unwrap()
    }

    /// REQ-PGE-250, REQ-PGE-290: the saved bytes hold no text under the mark.
    #[test]
    fn flattened_page_leaves_no_text_bytes() {
        let src = secret_page(false);
        assert!(leaks(&src), "fixture must contain the secret");
        assert!(!leaks(&flatten_fixture(&src)));
    }

    /// REQ-PGE-270: a form field on the redacted page keeps no value bytes.
    #[test]
    fn flattened_page_drops_field_values() {
        let src = secret_page(true);
        assert!(leaks(&src), "fixture must contain the secret");
        assert!(!leaks(&flatten_fixture(&src)));
    }

    /// REQ-PGE-290: a flattened page keeps the displayed size, and empty bitmaps are refused.
    #[test]
    fn flattened_page_keeps_display_size_and_checks_bitmap() {
        let src = secret_page(false);
        let rgba = vec![255u8; 400 * 200 * 4];
        let out = flatten_page(&src, 0, &rgba, 400, 200, 2.0).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
        let media = nums::<4>(page.get(b"MediaBox").unwrap().as_array().unwrap()).unwrap();
        assert_eq!(media, [0.0, 0.0, 200.0, 100.0]);
        assert!(flatten_page(&src, 0, &[], 0, 5, 1.0).is_err());
        assert!(flatten_page(&src, 0, &[], 5, 0, 1.0).is_err());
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

    fn stream_bytes(bytes: &[u8]) -> Vec<Vec<u8>> {
        Document::load_mem(bytes)
            .unwrap()
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter_map(|s| s.get_plain_content().ok())
            .collect()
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

    fn helvetica() -> Dictionary {
        dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
            "FirstChar" => 32, "LastChar" => 126, "Widths" => vec![556.into(); 95],
        }
    }

    const USER_MARK: [f32; 4] = [10.0, 50.0, 180.0, 90.0];

    fn feed(w: &mut Walker<'_>, src: &str) {
        for op in &Content::decode_strict(src.as_bytes()).unwrap().operations {
            w.step(op).unwrap();
        }
    }

    fn approx(got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-3, "{got:?} != {want:?}");
        }
    }

    fn real(o: &Object) -> f32 {
        match o {
            Object::Real(v) => *v,
            other => panic!("{other:?}"),
        }
    }

    /// REQ-PGE-250: the state operators set the values that glyph and path boxes use.
    #[test]
    fn walker_tracks_text_and_stroke_state() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
        feed(&mut w, "1 M 2 j 3 w 4 Tc 5 Tw 6 TL 7 Ts 8 Tz 9 Tr");
        assert_eq!((w.gs.ml, w.gs.lj, w.gs.lw), (1.0, 2.0, 3.0));
        assert_eq!((w.gs.tc, w.gs.tw, w.gs.tl, w.gs.ts), (4.0, 5.0, 6.0, 7.0));
        assert_eq!((w.gs.th, w.gs.tr), (0.08, 9));
    }

    /// REQ-PGE-250: q and Q restore the matrix, BT resets the text matrix, and T* and TD move the line.
    #[test]
    fn walker_restores_state_and_moves_text_lines() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
        feed(&mut w, "q 1 0 0 1 5 5 cm Q");
        assert_eq!(w.gs.ctm, IDENTITY);
        assert!(w.stack.is_empty());
        feed(&mut w, "1 0 0 1 3 4 Tm BT");
        assert_eq!((w.tm, w.tlm), (IDENTITY, IDENTITY));
        assert!(w.text);
        feed(&mut w, "ET");
        assert!(!w.text);
        feed(&mut w, "1 0 0 1 10 100 Tm 12 TL T*");
        assert_eq!((w.tlm[4], w.tlm[5]), (10.0, 88.0));
        feed(&mut w, "BT 10 20 TD");
        assert_eq!((w.gs.tl, w.tlm[4], w.tlm[5]), (-20.0, 10.0, 20.0));
    }

    /// REQ-PGE-250: path operators record clips and rectangle corners.
    #[test]
    fn walker_records_clips_and_rectangles() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
        feed(&mut w, "100 40 -50 20 re");
        assert_eq!(w.path, Some([50.0, 40.0, 100.0, 60.0]));
        for op in ["W", "W*"] {
            let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
            feed(&mut w, op);
            assert!(w.clip, "{op}");
        }
    }

    /// REQ-PGE-260: a stroke grows by half the line width times the join, in device space.
    #[test]
    fn stroke_box_grows_by_half_width_times_join() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let base = [1.0, 2.0, 11.0, 12.0];
        let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
        w.gs.lw = 2.0;
        w.gs.ml = 10.0;
        approx(&w.stroke(base), &[-9.0, -8.0, 21.0, 22.0]);
        w.gs.ml = 1.0;
        approx(
            &w.stroke(base),
            &[1.0 - SQRT_2, 2.0 - SQRT_2, 11.0 + SQRT_2, 12.0 + SQRT_2],
        );
        w.gs.lj = 1.0;
        w.gs.ctm = [2.0, 0.0, 0.0, 3.0, 0.0, 0.0];
        approx(
            &w.stroke(base),
            &[
                1.0 - 2.0 * SQRT_2,
                2.0 - 3.0 * SQRT_2,
                11.0 + 2.0 * SQRT_2,
                12.0 + 3.0 * SQRT_2,
            ],
        );
    }

    /// REQ-PGE-260, REQ-PGE-310: inline images and shadings under a mark fall back to raster.
    #[test]
    fn inline_images_and_shadings_under_the_mark_fall_back() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
        w.gs.ctm = [100.0, 0.0, 0.0, 100.0, 20.0, 60.0];
        assert!(w.step(&Operation::new("BI", vec![])).is_none());
        w.gs.ctm = IDENTITY;
        assert!(w.step(&Operation::new("BI", vec![])).is_some());
        let shading = Operation::new("sh", vec![Object::Name(b"Sh0".to_vec())]);
        assert!(w.step(&shading).is_none());
        let mut open = Walker::new(&doc, vec![], vec![], BLACK, &budget);
        assert!(open.step(&shading).is_some());
    }

    /// REQ-PGE-260: stroke and fill color operators end pattern paint for stroking.
    #[test]
    fn color_operators_end_pattern_stroke_paint() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        for src in ["/DeviceRGB CS", "0 SC", "0.5 G", "0 0 0 K", "0 0 1 RG"] {
            let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
            w.gs.pattern = [true, true];
            feed(&mut w, src);
            assert_eq!(w.gs.pattern, [true, false], "{src}");
        }
    }

    /// REQ-PGE-250, REQ-PGE-310: marked content with replacement text stays locked until its end marker.
    #[test]
    fn marked_content_locks_until_its_end_marker() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let mut w = Walker::new(&doc, vec![], vec![USER_MARK], BLACK, &budget);
        feed(&mut w, "/Span << /ActualText (x) >> BDC");
        assert!(w.locked());
        feed(&mut w, "/Tag BMC EMC");
        assert!(w.locked());
        feed(&mut w, "EMC");
        assert!(!w.locked());
    }

    fn show_walker<'a>(
        doc: &'a Document,
        res: &'a Dictionary,
        budget: &'a Cell<usize>,
    ) -> Walker<'a> {
        let mut w = Walker::new(doc, vec![res], vec![USER_MARK], BLACK, budget);
        w.gs.font = b"F1".to_vec();
        w.gs.fs = 24.0;
        w.tm = [1.0, 0.0, 0.0, 1.0, 20.0, 60.0];
        w
    }

    /// REQ-PGE-250: removed glyphs leave offsets with their advance, and the text matrix moves by every advance.
    #[test]
    fn show_replaces_removed_glyphs_by_offsets_of_equal_advance() {
        let doc = Document::new();
        let res = dictionary! { "Font" => dictionary! { "F1" => helvetica() } };
        let budget = Cell::new(MAX_CONTENT);
        let mut w = show_walker(&doc, &res, &budget);
        w.gs.tc = 2.0;
        w.gs.tw = 3.0;
        let (items, hit) = w.show(b"SE C").unwrap();
        assert!(hit);
        let offsets: Vec<f32> = items.iter().map(real).collect();
        approx(&offsets, &[-639.3333, -639.3333, -764.3333, -639.3333]);
        approx(&[w.tm[4]], &[84.376]);
    }

    /// REQ-PGE-250: text before the first removed glyph stays in place, in front of the offset.
    #[test]
    fn show_keeps_text_before_the_first_removed_glyph() {
        let doc = Document::new();
        let res = dictionary! { "Font" => dictionary! { "F1" => helvetica() } };
        let budget = Cell::new(MAX_CONTENT);
        let mut w = show_walker(&doc, &res, &budget);
        w.tm = [1.0, 0.0, 0.0, 1.0, -20.0, 60.0];
        let (items, hit) = w.show(b"keS").unwrap();
        assert!(hit);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], string(b"ke".to_vec()));
        approx(&[real(&items[1])], &[-556.0]);
    }

    /// REQ-PGE-250, REQ-PGE-310: glyph boxes use the font size and the horizontal scale, and a zero size fails.
    #[test]
    fn show_glyph_box_uses_font_size_and_scale() {
        let doc = Document::new();
        let res = dictionary! { "Font" => dictionary! { "F1" => helvetica() } };
        let budget = Cell::new(MAX_CONTENT);
        let mut w = show_walker(&doc, &res, &budget);
        w.gs.th = 0.5;
        w.tm = [1.0, 0.0, 0.0, 1.0, 0.0, 60.0];
        let (_, hit) = w.show(b"S").unwrap();
        assert!(!hit);
        w.gs.th = 1.0;
        w.tm = [1.0, 0.0, 0.0, 1.0, 20.0, 60.0];
        w.gs.fs = f32::EPSILON;
        assert_eq!(w.show(b"S").map(|(_, hit)| hit), Some(true));
        w.gs.fs = 0.0;
        assert!(w.show(b"S").is_none());
    }

    /// REQ-PGE-310: text rendered with a clipping mode falls back to raster.
    #[test]
    fn clipping_text_modes_fall_back() {
        let doc = Document::new();
        let res = dictionary! { "Font" => dictionary! { "F1" => helvetica() } };
        let budget = Cell::new(MAX_CONTENT);
        let mut w = show_walker(&doc, &res, &budget);
        w.gs.tr = 0;
        assert!(w.show(b"S").unwrap().1);
        for mode in [4, 7] {
            w.gs.tr = mode;
            assert!(w.show(b"S").is_none(), "{mode}");
        }
    }

    /// REQ-PGE-250: simple font widths cover only the codes from FirstChar to LastChar.
    #[test]
    fn simple_font_widths_stop_at_last_char() {
        let doc = Document::new();
        let dict = dictionary! {
            "Subtype" => "TrueType", "FirstChar" => 32, "LastChar" => 34,
            "Widths" => vec![500.into(); 10],
        };
        let (font, _) = load_font(&doc, &dict).unwrap();
        assert!(font.glyphs(&[32]).is_some());
        assert!(font.glyphs(&[34]).is_some());
        assert!(font.glyphs(&[35]).is_none());
    }

    /// REQ-PGE-250: composite fonts need Identity-H and take widths from the descendant font.
    #[test]
    fn composite_font_widths_come_from_the_descendant() {
        let doc = Document::new();
        let cid = dictionary! {
            "DW" => 900,
            "W" => vec![1.into(), Object::Array(vec![500.into(), 600.into()])],
        };
        let dict = dictionary! {
            "Subtype" => "Type0", "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Dictionary(cid)],
        };
        let (font, _) = load_font(&doc, &dict).unwrap();
        assert_eq!(
            font.glyphs(&[0, 1, 0, 3]),
            Some(vec![(vec![0, 1], false, 500.0), (vec![0, 3], false, 900.0)])
        );
        assert!(font.glyphs(&[0, 1, 0]).is_none());
        let mut other = dict.clone();
        other.set("Encoding", "UniJIS-UCS2-H");
        assert!(load_font(&doc, &other).is_none());
    }

    /// REQ-PGE-250: CID width arrays accept the list form and the first-last form, within limits.
    #[test]
    fn cid_width_arrays_accept_lists_and_ranges() {
        let doc = Document::new();
        let widths = Object::Array(vec![
            1.into(),
            Object::Array(vec![500.into(), 600.into()]),
            10.into(),
            12.into(),
            700.into(),
            20.into(),
            Object::Array(vec![800.into()]),
            30.into(),
            30.into(),
            900.into(),
        ]);
        let want = HashMap::from([
            (1, 500.0),
            (2, 600.0),
            (10, 700.0),
            (11, 700.0),
            (12, 700.0),
            (20, 800.0),
            (30, 900.0),
        ]);
        assert_eq!(cid_widths(&doc, &widths), Some(want));
        let range =
            |first: i32, last: i32| Object::Array(vec![first.into(), last.into(), 500.into()]);
        for (first, last) in [(10, 5), (2, 70_002)] {
            assert!(cid_widths(&doc, &range(first, last)).is_none());
        }
        assert_eq!(
            cid_widths(&doc, &range(0, 65_535)).map(|m| m.len()),
            Some(65_536)
        );
        assert_eq!(
            cid_widths(&doc, &range(60_000, 70_000)).map(|m| m.len()),
            Some(10_001)
        );
    }

    /// REQ-PGE-250: glyph boxes use the font box, clamped to at least -0.3 and 1.0 em.
    #[test]
    fn glyph_box_uses_the_font_bounding_box() {
        let doc = Document::new();
        assert_eq!(extent(&doc, &dictionary! {}), [-0.3, 1.0]);
        let tall = dictionary! {
            "FontDescriptor" => dictionary! {
                "FontBBox" => vec![0.into(), (-100).into(), 1000.into(), 2500.into()],
            },
        };
        assert_eq!(extent(&doc, &tall), [-0.3, 2.5]);
        let deep = dictionary! {
            "FontDescriptor" => dictionary! {
                "FontBBox" => vec![0.into(), (-2000).into(), 1000.into(), 500.into()],
            },
        };
        assert_eq!(extent(&doc, &deep), [-2.0, 1.0]);
    }

    /// REQ-PGE-280: a box covers each pixel from its floored top left to its ceiled bottom right.
    #[test]
    fn burn_covers_pixels_touched_by_the_box() {
        let mut rgba = vec![0u8; 10 * 10 * 4];
        burn(&mut rgba, 10, 10, 2.0, &[[1.0, 1.0, 2.0, 2.0]], [9, 8, 7]);
        for y in 0..10u32 {
            for x in 0..10u32 {
                let i = ((y * 10 + x) * 4) as usize;
                let inside = (2..6).contains(&x) && (2..6).contains(&y);
                let want: [u8; 4] = if inside { [9, 8, 7, 255] } else { [0, 0, 0, 0] };
                assert_eq!(&rgba[i..i + 4], &want, "{x},{y}");
            }
        }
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
            annot_rect(&dictionary! { "Rect" => vec![10.into(), 20.into(), 5.into(), 2.into()] }),
            Some([5.0, 2.0, 10.0, 20.0])
        );
        assert_eq!(annot_rect(&dictionary! {}), None);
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
