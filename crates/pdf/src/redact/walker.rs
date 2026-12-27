use super::font::{load_font, Shaped};
use super::{
    bbox, fill_pixel, hits, invert, mul, shift, span, union, Images, Matrix, IDENTITY, UNIT,
};
use crate::util::{field, nums};
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, Stream};
use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::SQRT_2;
use std::rc::Rc;

const MAX_DEPTH: usize = 16;
const TEXT_RENDER_CLIP_START: i64 = 4;
const MITER_LINE_JOIN: f32 = 0.0;
const SPACE_BYTE: u8 = b' ';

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

/// Outcome of handling a single content-stream operator.
enum Emit {
    /// Emit the original operator unchanged.
    Keep,
    /// Operator was already emitted or replaced (or intentionally dropped).
    Handled,
}

/// PDF graphics and text state tracked while walking a page or form content stream.
#[derive(Clone)]
pub(super) struct Gs {
    /// Current transformation matrix.
    pub(super) ctm: Matrix,
    /// Resource name of the active font (`/Tf`).
    pub(super) font: Vec<u8>,
    /// Active font size in text space units (`/Tf`).
    pub(super) fs: f32,
    /// Character spacing (`Tc`).
    pub(super) tc: f32,
    /// Word spacing (`Tw`).
    pub(super) tw: f32,
    /// Horizontal scaling factor (`Tz / 100`).
    pub(super) th: f32,
    /// Text leading (`TL`).
    pub(super) tl: f32,
    /// Text rise (`Ts`).
    pub(super) ts: f32,
    /// Text rendering mode (`Tr`).
    pub(super) tr: i64,
    /// Whether `[fill, stroke]` currently paints with a Pattern color space.
    pub(super) pattern: [bool; 2],
    /// Whether a soft mask is active via `ExtGState`.
    pub(super) smask: bool,
    /// Stroke line width (`w` / `LW`).
    pub(super) lw: f32,
    /// Miter limit (`M` / `ML`).
    pub(super) ml: f32,
    /// Line join style (`j` / `LJ`).
    pub(super) lj: f32,
}

impl Default for Gs {
    fn default() -> Self {
        Self {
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
            lj: MITER_LINE_JOIN,
        }
    }
}

pub(super) struct Walker<'a> {
    doc: &'a Document,
    resources: Vec<&'a Dictionary>,
    budget: &'a Cell<usize>,
    depth: usize,
    marks: &'a [[f32; 4]],
    fill: [u8; 3],
    fonts: HashMap<Vec<u8>, Option<Rc<Shaped>>>,
    pub(super) gs: Gs,
    pub(super) stack: Vec<Gs>,
    pub(super) tm: Matrix,
    pub(super) tlm: Matrix,
    pending: Vec<Operation>,
    pub(super) path: Option<[f32; 4]>,
    pub(super) clip: bool,
    out: Vec<Operation>,
    marked: Vec<bool>,
    images: Images,
    pub(super) text: bool,
}

impl<'a> Walker<'a> {
    pub(super) fn new(
        doc: &'a Document,
        resources: Vec<&'a Dictionary>,
        marks: &'a [[f32; 4]],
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
            gs: Gs::default(),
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

    pub(super) fn run(mut self, ops: &[Operation]) -> Option<(Vec<Operation>, Images)> {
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
        if self.path.is_some_and(|b| hits(b, self.marks)) {
            return None;
        }
        self.out.append(&mut self.pending);
        self.path = None;
        self.clip = false;
        Some(())
    }

    pub(super) fn step(&mut self, op: &Operation) -> Option<()> {
        let name = op.operator.as_str();
        if is_path_op(name) {
            return self.path_op(op);
        }
        self.flush()?;
        let args = op.operands.as_slice();
        let emit = if let Some(e) = self.step_graphics_state(name, args)? {
            e
        } else if let Some(e) = self.step_text_state(name, args)? {
            e
        } else if let Some(e) = self.step_text_show(op)? {
            e
        } else if let Some(e) = self.step_paint_and_mark(name, args)? {
            e
        } else {
            Emit::Keep
        };
        if matches!(emit, Emit::Keep) {
            self.out.push(op.clone());
        }
        Some(())
    }

    fn step_graphics_state(&mut self, name: &str, args: &[Object]) -> Option<Option<Emit>> {
        match name {
            "q" => self.stack.push(self.gs.clone()),
            "Q" => {
                if let Some(gs) = self.stack.pop() {
                    self.gs = gs;
                } else {
                    return Some(Some(Emit::Handled));
                }
            }
            "cm" => {
                let m = nums::<6>(args)?;
                self.gs.ctm = mul(m, self.gs.ctm);
            }
            "w" => self.gs.lw = nums::<1>(args)?[0],
            "M" => self.gs.ml = nums::<1>(args)?[0],
            "j" => self.gs.lj = nums::<1>(args)?[0],
            "gs" => self.ext_gstate(args.first()?.as_name().ok()?)?,
            _ => return Some(None),
        }
        Some(Some(Emit::Keep))
    }

    fn step_text_state(&mut self, name: &str, args: &[Object]) -> Option<Option<Emit>> {
        match name {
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
            _ => return Some(None),
        }
        Some(Some(Emit::Keep))
    }

    fn step_text_show(&mut self, op: &Operation) -> Option<Option<Emit>> {
        let args = op.operands.as_slice();
        match op.operator.as_str() {
            "Tj" => {
                let (items, hit) = self.show(args.first()?.as_str().ok()?)?;
                if hit {
                    self.push_tj(items);
                    Some(Some(Emit::Handled))
                } else {
                    Some(Some(Emit::Keep))
                }
            }
            "TJ" => {
                self.tj(op)?;
                Some(Some(Emit::Handled))
            }
            "'" => {
                self.newline();
                let (items, hit) = self.show(args.first()?.as_str().ok()?)?;
                if hit {
                    self.out.push(Operation::new("T*", vec![]));
                    self.push_tj(items);
                    Some(Some(Emit::Handled))
                } else {
                    Some(Some(Emit::Keep))
                }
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
                    Some(Some(Emit::Handled))
                } else {
                    Some(Some(Emit::Keep))
                }
            }
            _ => Some(None),
        }
    }

    fn step_paint_and_mark(&mut self, name: &str, args: &[Object]) -> Option<Option<Emit>> {
        match name {
            "Do" => self.xobject(args.first()?.as_name().ok()?)?,
            "BI" => {
                if hits(bbox(self.gs.ctm, UNIT), self.marks) {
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
            "BMC" => self.marked.push(false),
            "BDC" => {
                let alternate = self.alternate(args.get(1)?);
                self.marked.push(alternate);
            }
            "EMC" => {
                self.marked.pop();
            }
            _ => return Some(None),
        }
        Some(Some(Emit::Keep))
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
                if self.path.is_some_and(|b| hits(b, self.marks)) {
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
                let coords = args
                    .iter()
                    .map(|o| o.as_float().ok())
                    .collect::<Option<Vec<f32>>>()?;
                for p in coords.as_chunks::<2>().0 {
                    self.path = union(self.path, bbox(ctm, [p[0], p[1], p[0], p[1]]));
                }
                self.pending.push(op.clone());
            }
        }
        Some(())
    }

    pub(super) fn stroke(&self, b: [f32; 4]) -> [f32; 4] {
        let [a, bb, c, d, _, _] = self.gs.ctm;
        let join = if self.gs.lj == MITER_LINE_JOIN {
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
                let n = part.as_float().ok()?;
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
    pub(super) fn show(&mut self, bytes: &[u8]) -> Option<(Vec<Object>, bool)> {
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
            let spacing = if single && raw[0] == SPACE_BYTE {
                tw
            } else {
                0.0
            };
            let glyph = bbox(
                mul(mul([fs * th, 0.0, 0.0, fs, 0.0, ts], self.tm), ctm),
                [0.0, low, w / 1000.0, high],
            );
            if hits(glyph, self.marks) {
                if tr >= TEXT_RENDER_CLIP_START || self.locked() {
                    return None;
                }
                hit = true;
                if !kept.is_empty() {
                    items.push(Object::string_literal(std::mem::take(&mut kept)));
                }
                items.push(Object::Real(-(w + 1000.0 * (tc + spacing) / fs)));
            } else {
                kept.extend_from_slice(raw);
            }
            self.tm = mul(shift((w / 1000.0 * fs + tc + spacing) * th, 0.0), self.tm);
        }
        if !kept.is_empty() {
            items.push(Object::string_literal(kept));
        }
        Some((items, hit))
    }

    fn font(&mut self) -> Option<Rc<Shaped>> {
        if let Some(font) = self.fonts.get(&self.gs.font) {
            return font.clone();
        }
        let doc = self.doc;
        let loaded = self
            .resource(b"Font", &self.gs.font)
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_dict().ok())
            .and_then(|d| load_font(doc, d))
            .map(Rc::new);
        self.fonts.insert(self.gs.font.clone(), loaded.clone());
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
        if !hits(bbox(self.gs.ctm, UNIT), self.marks) {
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
        for m in self.marks {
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
        let mut inner = Walker::new(doc, resources, self.marks, self.fill, self.budget);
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

    pub(super) fn locked(&self) -> bool {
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
                *value = o.as_float().ok()?;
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

fn is_path_op(name: &str) -> bool {
    matches!(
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
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::MAX_CONTENT;
    use lopdf::dictionary;

    const BLACK: [u8; 3] = [0, 0, 0];
    const USER_MARK: [f32; 4] = [10.0, 50.0, 180.0, 90.0];

    fn helvetica() -> Dictionary {
        dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
            "FirstChar" => 32, "LastChar" => 126, "Widths" => vec![556.into(); 95],
        }
    }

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

    fn show_walker<'a>(
        doc: &'a Document,
        res: &'a Dictionary,
        marks: &'a [[f32; 4]],
        budget: &'a Cell<usize>,
    ) -> Walker<'a> {
        let mut w = Walker::new(doc, vec![res], marks, BLACK, budget);
        w.gs.font = b"F1".to_vec();
        w.gs.fs = 24.0;
        w.tm = [1.0, 0.0, 0.0, 1.0, 20.0, 60.0];
        w
    }

    /// REQ-PGE-250: the state operators set the values that glyph and path boxes use.
    #[test]
    fn walker_tracks_text_and_stroke_state() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let marks = [USER_MARK];
        let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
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
        let marks = [USER_MARK];
        let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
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
        let marks = [USER_MARK];
        let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
        feed(&mut w, "100 40 -50 20 re");
        assert_eq!(w.path, Some([50.0, 40.0, 100.0, 60.0]));
        for op in ["W", "W*"] {
            let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
            feed(&mut w, op);
            assert!(w.clip, "{op}");
        }
    }

    /// REQ-PGE-260: a stroke grows by half the line width times the join, in device space.
    #[test]
    fn stroke_box_grows_by_half_width_times_join() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let marks = [USER_MARK];
        let base = [1.0, 2.0, 11.0, 12.0];
        let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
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
        let marks = [USER_MARK];
        let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
        w.gs.ctm = [100.0, 0.0, 0.0, 100.0, 20.0, 60.0];
        assert!(w.step(&Operation::new("BI", vec![])).is_none());
        w.gs.ctm = IDENTITY;
        assert!(w.step(&Operation::new("BI", vec![])).is_some());
        let shading = Operation::new("sh", vec![Object::Name(b"Sh0".to_vec())]);
        assert!(w.step(&shading).is_none());
        let mut open = Walker::new(&doc, vec![], &[], BLACK, &budget);
        assert!(open.step(&shading).is_some());
    }

    /// REQ-PGE-260: stroke and fill color operators end pattern paint for stroking.
    #[test]
    fn color_operators_end_pattern_stroke_paint() {
        let doc = Document::new();
        let budget = Cell::new(MAX_CONTENT);
        let marks = [USER_MARK];
        for src in ["/DeviceRGB CS", "0 SC", "0.5 G", "0 0 0 K", "0 0 1 RG"] {
            let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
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
        let marks = [USER_MARK];
        let mut w = Walker::new(&doc, vec![], &marks, BLACK, &budget);
        feed(&mut w, "/Span << /ActualText (x) >> BDC");
        assert!(w.locked());
        feed(&mut w, "/Tag BMC EMC");
        assert!(w.locked());
        feed(&mut w, "EMC");
        assert!(!w.locked());
    }

    /// REQ-PGE-250: removed glyphs leave offsets with their advance, and the text matrix moves by every advance.
    #[test]
    fn show_replaces_removed_glyphs_by_offsets_of_equal_advance() {
        let doc = Document::new();
        let res = dictionary! { "Font" => dictionary! { "F1" => helvetica() } };
        let budget = Cell::new(MAX_CONTENT);
        let marks = [USER_MARK];
        let mut w = show_walker(&doc, &res, &marks, &budget);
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
        let marks = [USER_MARK];
        let mut w = show_walker(&doc, &res, &marks, &budget);
        w.tm = [1.0, 0.0, 0.0, 1.0, -20.0, 60.0];
        let (items, hit) = w.show(b"keS").unwrap();
        assert!(hit);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], Object::string_literal(b"ke".to_vec()));
        approx(&[real(&items[1])], &[-556.0]);
    }

    /// REQ-PGE-250, REQ-PGE-310: glyph boxes use the font size and the horizontal scale, and a zero size fails.
    #[test]
    fn show_glyph_box_uses_font_size_and_scale() {
        let doc = Document::new();
        let res = dictionary! { "Font" => dictionary! { "F1" => helvetica() } };
        let budget = Cell::new(MAX_CONTENT);
        let marks = [USER_MARK];
        let mut w = show_walker(&doc, &res, &marks, &budget);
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
        let marks = [USER_MARK];
        let mut w = show_walker(&doc, &res, &marks, &budget);
        w.gs.tr = 0;
        assert!(w.show(b"S").unwrap().1);
        for mode in [4, 7] {
            w.gs.tr = mode;
            assert!(w.show(b"S").is_none(), "{mode}");
        }
    }
}
