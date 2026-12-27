use super::{arrow_head, is_arrow, stroke_width, DEFAULT_FONT_SIZE, MARKUP, WRITTEN};
use crate::util::{
    bad, decode, dict_floats, dict_rect, ellipse_path, escape, helvetica_font, parse_da_font_size,
    pdf_nums, pdf_string,
};
use annowltate_domain::Result;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

pub(super) fn rg(c: [f32; 3]) -> String {
    format!("{} {} {}", c[0], c[1], c[2])
}

fn span(v: [f32; 4]) -> (f32, f32) {
    (
        v.into_iter().fold(f32::MAX, f32::min),
        v.into_iter().fold(f32::MIN, f32::max),
    )
}

pub(super) fn markup_body(sub: &[u8], quads: &[[f32; 8]], c: [f32; 3]) -> String {
    let col = rg(c);
    let mut s = String::new();
    for q in quads {
        let pts = [[q[0], q[1]], [q[2], q[3]], [q[4], q[5]], [q[6], q[7]]];
        if sub == b"Highlight" {
            let ((x0, x1), (y0, y1)) = (span(pts.map(|p| p[0])), span(pts.map(|p| p[1])));
            let (w, h) = (x1 - x0, y1 - y0);
            s.push_str(&format!("{col} rg {x0} {y0} {w} {h} re f\n"));
            continue;
        }
        let (dx, dy) = (q[2] - q[0], q[3] - q[1]);
        let len = dx.hypot(dy);
        let (dx, dy) = if len > 0.0 {
            (dx / len, dy / len)
        } else {
            (1.0, 0.0)
        };
        let ((x0, x1), (y0, y1)) = (
            span(pts.map(|p| p[0] * dx + p[1] * dy)),
            span(pts.map(|p| p[1] * dx - p[0] * dy)),
        );
        let at = |u: f32, v: f32| format!("{} {}", u * dx - v * dy, u * dy + v * dx);
        let h = y1 - y0;
        let lw = (h / 14.0).max(1.0);
        match sub {
            b"Underline" => s.push_str(&format!(
                "{col} RG {lw} w {} m {} l S\n",
                at(x0, y0 + lw / 2.0),
                at(x1, y0 + lw / 2.0)
            )),
            b"StrikeOut" => s.push_str(&format!(
                "{col} RG {lw} w {} m {} l S\n",
                at(x0, (y0 + y1) / 2.0),
                at(x1, (y0 + y1) / 2.0)
            )),
            _ => {
                let (step, amp) = ((h / 6.0).max(1.0), (h / 8.0).max(0.5));
                let n = (((x1 - x0) / step).ceil().max(0.0) as u32).min(4096);
                s.push_str(&format!("{col} RG {lw} w {} m ", at(x0, y0)));
                for i in 1..=n {
                    let x = (x0 + step * i as f32).min(x1);
                    let y = if i % 2 == 1 { y0 + amp } else { y0 };
                    s.push_str(&format!("{} l ", at(x, y)));
                }
                s.push_str("S\n");
            }
        }
    }
    s
}

pub(super) fn free_text_da(c: [f32; 3], size: f32, border: Option<[f32; 3]>) -> String {
    let stroke = border.map(|b| format!(" {} RG", rg(b))).unwrap_or_default();
    format!("/Helv {size} Tf {} rg{stroke}", rg(c))
}

pub(super) fn free_text_border(d: &Dictionary) -> Option<[f32; 3]> {
    let words: Vec<&[u8]> = d
        .get(b"DA")
        .and_then(Object::as_str)
        .ok()?
        .split(|c| c.is_ascii_whitespace())
        .collect();
    let at = words.iter().position(|w| *w == b"RG")?;
    let parse = |w: &&[u8]| std::str::from_utf8(w).ok()?.parse::<f32>().ok();
    words
        .get(at.checked_sub(3)?..at)?
        .iter()
        .map(parse)
        .collect::<Option<Vec<f32>>>()?
        .try_into()
        .ok()
}

fn border_ops(d: &Dictionary, size: [f32; 2]) -> String {
    free_text_border(d).map_or_else(String::new, |b| {
        let w = stroke_width(d);
        format!(
            "{} RG {w} w {} {} {} {} re S\n",
            rg(b),
            w / 2.0,
            w / 2.0,
            (size[0] - w).max(0.0),
            (size[1] - w).max(0.0)
        )
    })
}

pub(super) fn font_size(d: &Dictionary) -> f32 {
    d.get(b"DA")
        .and_then(Object::as_str)
        .ok()
        .and_then(parse_da_font_size)
        .filter(|s| *s > 0.0)
        .unwrap_or(DEFAULT_FONT_SIZE)
}

pub(super) fn line_body(p: [(f32, f32); 2], arrow: bool, width: f32, c: [f32; 3]) -> String {
    let ((x0, y0), (x1, y1)) = (p[0], p[1]);
    let mut s = format!("{} RG {width} w 1 J {x0} {y0} m {x1} {y1} l S\n", rg(c));
    if arrow {
        let (dx, dy) = (x0 - x1, y0 - y1);
        let len = dx.hypot(dy).max(0.001);
        let head = arrow_head(width).min(len);
        let (ux, uy) = (dx / len, dy / len);
        for sign in [-1.0f32, 1.0] {
            let (cos, sin) = (0.8660254f32, 0.5 * sign);
            let (rx, ry) = (ux * cos - uy * sin, ux * sin + uy * cos);
            s.push_str(&format!(
                "{x1} {y1} m {} {} l S\n",
                x1 + rx * head,
                y1 + ry * head
            ));
        }
    }
    s
}

fn form(bbox: [f32; 4], opacity: f32, body: Vec<u8>, mut resources: Dictionary) -> Stream {
    let mut content = Vec::new();
    if opacity < 1.0 {
        resources.set(
            "ExtGState",
            dictionary! { "GS" => dictionary! { "Type" => "ExtGState", "CA" => opacity, "ca" => opacity } },
        );
        content.extend_from_slice(b"/GS gs\n");
    }
    content.extend(body);
    Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => pdf_nums(&bbox),
            "Resources" => resources,
        },
        content,
    )
}

pub(super) fn set_matrix(doc: &mut Document, id: ObjectId, m: [f32; 6]) {
    if let Ok(Object::Stream(st)) = doc.get_object_mut(id) {
        st.dict.set("Matrix", pdf_nums(&m));
    }
}

pub(super) fn old_ap_matrix(doc: &Document, d: &Dictionary) -> Option<[f32; 6]> {
    let n = d.get(b"AP").ok()?.as_dict().ok()?.get(b"N").ok()?;
    let (_, Object::Stream(st)) = doc.dereference(n).ok()? else {
        return None;
    };
    dict_floats(&st.dict, b"Matrix").try_into().ok()
}

fn fill_prefix(d: &Dictionary) -> (String, &'static str) {
    match <[f32; 3]>::try_from(dict_floats(d, b"IC")) {
        Ok(f) => (format!("{} rg ", rg(f)), "b"),
        Err(_) => (String::new(), "S"),
    }
}

fn square_body(rect: [f32; 4], w: f32, c: [f32; 3], fill_color: &str, fill_op: &str) -> String {
    let [x0, y0, x1, y1] = rect;
    format!(
        "{fill_color}{} RG {w} w {} {} {} {} re {fill_op}\n",
        rg(c),
        x0 + w / 2.0,
        y0 + w / 2.0,
        (x1 - x0 - w).max(0.0),
        (y1 - y0 - w).max(0.0)
    )
}

fn circle_body(rect: [f32; 4], w: f32, c: [f32; 3], fill_color: &str, fill_op: &str) -> String {
    let [x0, y0, x1, y1] = rect;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (rx, ry) = ((x1 - x0 - w) / 2.0, (y1 - y0 - w) / 2.0);
    format!(
        "{fill_color}{} RG {w} w {} {fill_op}\n",
        rg(c),
        ellipse_path(cx, cy, rx, ry)
    )
}

fn ink_body(d: &Dictionary, w: f32, c: [f32; 3]) -> String {
    let mut s = format!("{} RG {w} w 1 J 1 j\n", rg(c));
    if let Ok(Object::Array(lists)) = d.get(b"InkList") {
        for list in lists {
            let Object::Array(a) = list else { continue };
            let pts: Vec<f32> = a.iter().filter_map(|o| o.as_float().ok()).collect();
            for (i, p) in pts.as_chunks::<2>().0.iter().enumerate() {
                let op = if i == 0 { "m" } else { "l" };
                s.push_str(&format!("{} {} {op}\n", p[0], p[1]));
            }
            s.push_str("S\n");
        }
    }
    s
}

fn free_text_form(d: &Dictionary, size: [f32; 2], c: [f32; 3], opacity: f32) -> Stream {
    let text = d
        .get(b"Contents")
        .and_then(Object::as_str)
        .map(decode)
        .unwrap_or_default();
    let font = font_size(d);
    let lead = font + 2.0;
    let mut content = format!(
        "{}BT /Helv {font} Tf {} rg {lead} TL 2 {} Td\n",
        border_ops(d, size),
        rg(c),
        size[1] - lead
    )
    .into_bytes();
    for line in text.lines() {
        content.push(b'(');
        content.extend(escape(&pdf_string(line)));
        content.extend_from_slice(b") Tj T*\n");
    }
    content.extend_from_slice(b"ET");
    form(
        [0.0, 0.0, size[0], size[1]],
        opacity,
        content,
        dictionary! { "Font" => dictionary! { "Helv" => helvetica_font() } },
    )
}

fn note_form(size: [f32; 2], c: [f32; 3], opacity: f32) -> Stream {
    let body = format!(
        "{} rg 0 0 0 RG 1 w 0.5 0.5 {} {} re b\n",
        rg(c),
        (size[0] - 1.0).max(0.0),
        (size[1] - 1.0).max(0.0)
    );
    form(
        [0.0, 0.0, size[0], size[1]],
        opacity,
        body.into_bytes(),
        Dictionary::new(),
    )
}

fn markup_form(sub: &[u8], d: &Dictionary, rect: [f32; 4], c: [f32; 3], opacity: f32) -> Stream {
    let gs =
        dictionary! { "Type" => "ExtGState", "BM" => "Multiply", "CA" => opacity, "ca" => opacity };
    let body = format!(
        "/GS gs\n{}",
        markup_body(sub, dict_floats(d, b"QuadPoints").as_chunks::<8>().0, c)
    );
    form(
        rect,
        1.0,
        body.into_bytes(),
        dictionary! { "ExtGState" => dictionary! { "GS" => gs } },
    )
}

/// REQ-ANN-220, REQ-FRM-170
/// Builds the normal appearance stream `/AP /N` of a shape or line from its dictionary. `None` for other subtypes.
pub(super) fn appearance(doc: &mut Document, d: &Dictionary) -> Result<Option<Object>> {
    let sub = d.get(b"Subtype").and_then(Object::as_name).map_err(bad)?;
    if !WRITTEN.contains(&sub) {
        return Ok(None);
    }
    let c: [f32; 3] = dict_floats(d, b"C").try_into().unwrap_or([0.0; 3]);
    let opacity = d
        .get(b"CA")
        .ok()
        .and_then(|o| o.as_float().ok())
        .unwrap_or(1.0);
    let w = stroke_width(d);
    let rect = dict_rect(d, b"Rect").ok_or_else(|| bad("rect"))?;
    let size = [rect[2] - rect[0], rect[3] - rect[1]];
    let stream = match sub {
        b"Text" => note_form(size, c, opacity),
        s if MARKUP.contains(&s) => markup_form(s, d, rect, c, opacity),
        b"FreeText" => free_text_form(d, size, c, opacity),
        b"Square" => {
            let (fill_color, fill_op) = fill_prefix(d);
            let body = square_body(rect, w, c, &fill_color, fill_op);
            form(rect, opacity, body.into_bytes(), Dictionary::new())
        }
        b"Circle" => {
            let (fill_color, fill_op) = fill_prefix(d);
            let body = circle_body(rect, w, c, &fill_color, fill_op);
            form(rect, opacity, body.into_bytes(), Dictionary::new())
        }
        b"Ink" => {
            let body = ink_body(d, w, c);
            form(rect, opacity, body.into_bytes(), Dictionary::new())
        }
        b"Line" => {
            let [x0, y0, x1, y1]: [f32; 4] =
                dict_floats(d, b"L").try_into().map_err(|_| bad("line"))?;
            let body = line_body([(x0, y0), (x1, y1)], is_arrow(d), w, c);
            form(rect, opacity, body.into_bytes(), Dictionary::new())
        }
        _ => return Ok(None),
    };
    Ok(Some(Object::Reference(doc.add_object(stream))))
}

/// Generates a new `/AP /N` stream for `d`, optionally applies `matrix`, and deletes the orphaned previous stream object.
pub(super) fn replace_appearance(
    doc: &mut Document,
    d: &mut Dictionary,
    matrix: Option<[f32; 6]>,
) -> Result<()> {
    let old = d
        .get(b"AP")
        .and_then(Object::as_dict)
        .and_then(|a| a.get(b"N"))
        .and_then(Object::as_reference)
        .ok();
    if let Some(ap) = appearance(doc, d)? {
        if let (Some(m), Object::Reference(r)) = (matrix, &ap) {
            set_matrix(doc, *r, m);
        }
        d.set("AP", dictionary! { "N" => ap });
        if let Some(old) = old {
            doc.objects.remove(&old);
        }
    }
    Ok(())
}
