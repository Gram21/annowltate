use crate::geom::geometry;
use crate::util::{
    append_page_content, bad, contains_bytes, decode, deref_dict, dict_rect, ellipse_path, encode,
    escape, helvetica_font, load_editable, looks_complete_pdf, page_id, page_resources,
    parse_da_font_size, pdf_string, resource_subdict, save_doc,
};
use annowltate_domain::Result;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub id: u32,
    pub kind: &'static str,
    pub name: String,
    pub value: String,
    pub checked: bool,
    pub multiline: bool,
    pub rect: [f32; 4],
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldKind {
    Text,
    Checkbox,
    Radio,
    Choice,
    Push,
}

impl FieldKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Checkbox => "checkbox",
            Self::Radio => "radio",
            Self::Choice => "choice",
            Self::Push => "push",
        }
    }
}

const FT_BTN_RADIO: i64 = 1 << 15;
const FT_BTN_PUSH: i64 = 1 << 16;
const FT_TX_MULTILINE: i64 = 1 << 12;
const FLAG_HIDDEN: i64 = 2;

fn ancestors(doc: &Document, widget: ObjectId) -> Vec<ObjectId> {
    let mut chain = vec![widget];
    while let Some(p) = doc
        .get_dictionary(*chain.last().unwrap_or(&widget))
        .ok()
        .and_then(|d| d.get(b"Parent").ok())
        .and_then(|o| o.as_reference().ok())
    {
        if chain.contains(&p) || chain.len() > 32 {
            break;
        }
        chain.push(p);
    }
    chain
}

fn inherited<'a>(doc: &'a Document, chain: &[ObjectId], key: &[u8]) -> Option<&'a Object> {
    chain
        .iter()
        .find_map(|id| doc.get_dictionary(*id).ok()?.get(key).ok())
}

fn multiline(doc: &Document, chain: &[ObjectId]) -> bool {
    inherited(doc, chain, b"Ff")
        .and_then(|o| o.as_i64().ok())
        .is_some_and(|f| f & FT_TX_MULTILINE != 0)
}

fn kind_of(doc: &Document, chain: &[ObjectId]) -> Option<FieldKind> {
    let ft = inherited(doc, chain, b"FT")?.as_name().ok()?;
    let flags = inherited(doc, chain, b"Ff")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    match ft {
        b"Tx" => Some(FieldKind::Text),
        b"Btn" if flags & FT_BTN_PUSH != 0 => Some(FieldKind::Push),
        b"Btn" if flags & FT_BTN_RADIO != 0 => Some(FieldKind::Radio),
        b"Btn" => Some(FieldKind::Checkbox),
        b"Ch" => Some(FieldKind::Choice),
        _ => None,
    }
}

fn editable_kind(doc: &Document, chain: &[ObjectId]) -> Option<FieldKind> {
    kind_of(doc, chain).filter(|&k| k != FieldKind::Push)
}

fn options(doc: &Document, chain: &[ObjectId]) -> Vec<String> {
    let Some(Object::Array(opt)) =
        inherited(doc, chain, b"Opt").and_then(|o| doc.dereference(o).ok().map(|(_, o)| o))
    else {
        return vec![];
    };
    opt.iter()
        .filter_map(|o| match doc.dereference(o).ok()?.1 {
            Object::Array(p) => p.first()?.as_str().ok().map(decode),
            o => o.as_str().ok().map(decode),
        })
        .collect()
}

fn full_name(doc: &Document, chain: &[ObjectId]) -> String {
    let parts: Vec<String> = chain
        .iter()
        .rev()
        .filter_map(|id| doc.get_dictionary(*id).ok()?.get(b"T").ok()?.as_str().ok())
        .map(decode)
        .collect();
    parts.join(".")
}

fn page_widgets(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let Ok(d) = doc.get_dictionary(page) else {
        return vec![];
    };
    let Some(annots) = d
        .get(b"Annots")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_array().ok())
    else {
        return vec![];
    };
    annots
        .iter()
        .filter_map(|o| o.as_reference().ok())
        .filter(|id| {
            doc.get_dictionary(*id)
                .ok()
                .and_then(|d| d.get(b"Subtype").ok()?.as_name().ok())
                == Some(b"Widget")
        })
        .collect()
}

fn all_widgets(doc: &Document) -> Vec<ObjectId> {
    doc.get_pages()
        .values()
        .flat_map(|&p| page_widgets(doc, p))
        .collect()
}

fn on_state(doc: &Document, widget: ObjectId) -> Option<Vec<u8>> {
    let ap = deref_dict(doc, doc.get_dictionary(widget).ok()?.get(b"AP").ok()?)?;
    let n = deref_dict(doc, ap.get(b"N").ok()?)?;
    n.iter().map(|(k, _)| k.clone()).find(|k| k != b"Off")
}

/// Lists the text and checkbox fields on a page. Rects are `[x, y, w, h]` from the top-left, in points.
pub fn fields(bytes: &[u8], page: u32) -> Result<Vec<Field>> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let pid = page_id(&doc, page)?;
    page_fields(&doc, pid)
}

/// Lists the fields of every page, in page order, from one parse of the document.
pub fn all_fields(bytes: &[u8]) -> Result<Vec<Vec<Field>>> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    doc.get_pages()
        .into_values()
        .map(|id| page_fields(&doc, id))
        .collect()
}

fn page_fields(doc: &Document, pid: ObjectId) -> Result<Vec<Field>> {
    let widgets = page_widgets(doc, pid);
    if widgets.is_empty() {
        return Ok(Vec::new());
    }
    let g = geometry(doc, pid)?;
    let tabs = doc
        .get_dictionary(pid)
        .ok()
        .and_then(|d| d.get(b"Tabs").ok()?.as_name().ok())
        .unwrap_or(b"R");
    let mut out = Vec::new();
    for w in widgets {
        let chain = ancestors(doc, w);
        let Some(kind) = editable_kind(doc, &chain) else {
            continue;
        };
        let Ok(d) = doc.get_dictionary(w) else {
            continue;
        };
        let Some(r) = dict_rect(d, b"Rect") else {
            continue;
        };
        let (a, b) = (g.unmap(r[0], r[1]), g.unmap(r[2], r[3]));
        let (x, y) = (a.0.min(b.0), a.1.min(b.1));
        let value = inherited(doc, &chain, b"V")
            .and_then(|o| o.as_str().ok())
            .map(decode)
            .unwrap_or_default();
        let checked = matches!(kind, FieldKind::Checkbox | FieldKind::Radio)
            && d.get(b"AS")
                .ok()
                .and_then(|o| o.as_name().ok())
                .is_some_and(|n| n != b"Off");
        out.push(Field {
            id: w.0,
            kind: kind.as_str(),
            name: full_name(doc, &chain),
            value: if matches!(kind, FieldKind::Text | FieldKind::Choice) {
                value
            } else {
                String::new()
            },
            checked,
            multiline: kind == FieldKind::Text && multiline(doc, &chain),
            rect: [x, y, (a.0 - b.0).abs(), (a.1 - b.1).abs()],
            options: if kind == FieldKind::Choice {
                options(doc, &chain)
            } else {
                vec![]
            },
        });
    }
    match tabs {
        b"A" | b"S" => {}
        b"C" => out.sort_by(|a, b| {
            a.rect[0]
                .total_cmp(&b.rect[0])
                .then(a.rect[1].total_cmp(&b.rect[1]))
        }),
        _ => out.sort_by(|a, b| {
            a.rect[1]
                .total_cmp(&b.rect[1])
                .then(a.rect[0].total_cmp(&b.rect[0]))
        }),
    }
    Ok(out)
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let len = line.chars().count() + word.chars().count() + usize::from(!line.is_empty());
            if len > width && !line.is_empty() {
                out.push(std::mem::take(&mut line));
            } else if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

fn text_appearance(text: &str, size: [f32; 2], font_size: f32, multiline: bool) -> Stream {
    let fs = if font_size > 0.0 {
        font_size
    } else {
        (size[1] - 4.0).clamp(6.0, 12.0)
    };
    let content = if multiline {
        let width = ((size[0] - 4.0) / (fs * 0.5)).max(1.0) as usize;
        let mut content = format!(
            "/Tx BMC q BT /Helv {fs} Tf 0 g {} TL 2 {} Td ",
            fs * 1.2,
            size[1] - fs - 2.0
        )
        .into_bytes();
        for (i, line) in wrap(text, width).iter().enumerate() {
            if i > 0 {
                content.extend_from_slice(b"T* ");
            }
            content.push(b'(');
            content.extend(escape(&pdf_string(line)));
            content.extend_from_slice(b") Tj ");
        }
        content.extend_from_slice(b"ET Q EMC");
        content
    } else {
        let mut content = format!(
            "/Tx BMC q BT /Helv {fs} Tf 0 g 2 {} Td (",
            (size[1] - fs) / 2.0 + fs * 0.2
        )
        .into_bytes();
        content.extend(escape(&pdf_string(text)));
        content.extend_from_slice(b") Tj ET Q EMC");
        content
    };
    form_stream(size, content)
}

fn form_stream(size: [f32; 2], content: Vec<u8>) -> Stream {
    Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), size[0].into(), size[1].into()],
            "Resources" => dictionary! { "Font" => dictionary! { "Helv" => helvetica_font() } },
        },
        content,
    )
}

fn frame(size: [f32; 2]) -> String {
    format!(
        "0.5 G 1 w 0.5 0.5 {} {} re S ",
        size[0] - 1.0,
        size[1] - 1.0
    )
}

fn button_stream(size: [f32; 2], radio: bool, on: bool) -> Stream {
    let [w, h] = size;
    let content = if radio {
        let mut s = format!(
            "0.5 G 1 w {} S",
            ellipse_path(w / 2.0, h / 2.0, w / 2.0 - 0.5, h / 2.0 - 0.5)
        );
        if on {
            s.push_str(&format!(
                " 0 g {} f",
                ellipse_path(w / 2.0, h / 2.0, w * 0.25, h * 0.25)
            ));
        }
        s
    } else {
        let mut s = frame(size);
        if on {
            s.push_str(&format!(
                "0 g {} {} {} {} re f",
                w * 0.2,
                h * 0.2,
                w * 0.6,
                h * 0.6
            ));
        }
        s
    };
    form_stream(size, content.into_bytes())
}

fn font_size(doc: &Document, chain: &[ObjectId]) -> f32 {
    inherited(doc, chain, b"DA")
        .and_then(|o| o.as_str().ok())
        .and_then(parse_da_font_size)
        .unwrap_or(0.0)
}

fn holder_of(doc: &Document, chain: &[ObjectId], widget: ObjectId) -> ObjectId {
    *chain
        .iter()
        .find(|c| {
            doc.get_dictionary(**c)
                .is_ok_and(|d| d.has(b"FT") || d.has(b"V"))
        })
        .unwrap_or(&widget)
}

/// Sets a text or choice field to `value`, selects a radio button or sets a checkbox to checked when `value` is non-empty.
pub fn set_field(bytes: &[u8], id: u32, value: &str) -> Result<Vec<u8>> {
    let mut doc = load_editable(bytes)?;
    let widget = doc
        .objects
        .keys()
        .copied()
        .find(|k| k.0 == id)
        .ok_or_else(|| bad("unknown field"))?;
    settle(&mut doc)?;
    set_value(&mut doc, widget, value)?;
    save_doc(doc)
}

fn widget_size(doc: &Document, widget: ObjectId) -> Option<[f32; 2]> {
    let r = dict_rect(doc.get_dictionary(widget).ok()?, b"Rect")?;
    Some([r[2] - r[0], r[3] - r[1]])
}

fn set_text_appearance(
    doc: &mut Document,
    widget: ObjectId,
    chain: &[ObjectId],
    value: &str,
    size: [f32; 2],
) -> Result<()> {
    let ap = doc.add_object(text_appearance(
        value,
        size,
        font_size(doc, chain),
        multiline(doc, chain),
    ));
    doc.get_dictionary_mut(widget)
        .map_err(bad)?
        .set("AP", dictionary! { "N" => ap });
    Ok(())
}

/// REQ-FRM-10, REQ-FRM-20, REQ-FRM-30, REQ-FRM-50
fn set_value(doc: &mut Document, widget: ObjectId, value: &str) -> Result<()> {
    let chain = ancestors(doc, widget);
    let kind = editable_kind(doc, &chain).ok_or_else(|| bad("unsupported field"))?;
    let holder = holder_of(doc, &chain, widget);
    match kind {
        FieldKind::Text | FieldKind::Choice => {
            let size = widget_size(doc, widget).ok_or_else(|| bad("field rect"))?;
            doc.get_dictionary_mut(holder)
                .map_err(bad)?
                .set("V", Object::string_literal(encode(value)));
            set_text_appearance(doc, widget, &chain, value, size)?;
            for k in field_widgets(doc, holder, widget) {
                let Some(size) = widget_size(doc, k).filter(|_| k != widget) else {
                    continue;
                };
                let chain = ancestors(doc, k);
                set_text_appearance(doc, k, &chain, value, size)?;
            }
        }
        FieldKind::Radio => {
            let own = on_state(doc, widget).ok_or_else(|| bad("radio without on state"))?;
            let chosen = if value.is_empty() {
                b"Off".to_vec()
            } else {
                own
            };
            select_state(doc, holder, widget, chosen)?;
        }
        FieldKind::Checkbox => {
            let name = if value.is_empty() {
                b"Off".to_vec()
            } else {
                on_state(doc, widget).ok_or_else(|| bad("checkbox without on state"))?
            };
            select_state(doc, holder, widget, name)?;
        }
        FieldKind::Push => unreachable!(),
    }
    Ok(())
}

fn field_widgets(doc: &Document, holder: ObjectId, widget: ObjectId) -> Vec<ObjectId> {
    doc.get_dictionary(holder)
        .ok()
        .and_then(|d| d.get(b"Kids").ok()?.as_array().ok())
        .map(|k| {
            k.iter()
                .filter_map(|o| o.as_reference().ok())
                .filter(|k| *k == widget || doc.get_dictionary(*k).is_ok_and(|d| !d.has(b"T")))
                .collect()
        })
        .unwrap_or_else(|| vec![widget])
}

fn select_state(
    doc: &mut Document,
    holder: ObjectId,
    widget: ObjectId,
    chosen: Vec<u8>,
) -> Result<()> {
    for k in field_widgets(doc, holder, widget) {
        let state = match on_state(doc, k) {
            Some(s) if s == chosen => s,
            _ => b"Off".to_vec(),
        };
        doc.get_dictionary_mut(k)
            .map_err(bad)?
            .set("AS", Object::Name(state));
    }
    doc.get_dictionary_mut(holder)
        .map_err(bad)?
        .set("V", Object::Name(chosen));
    Ok(())
}

fn need_appearances(doc: &Document) -> bool {
    acroform(doc)
        .and_then(|f| f.get(b"NeedAppearances").ok()?.as_bool().ok())
        .unwrap_or(false)
}

fn acroform(doc: &Document) -> Option<&Dictionary> {
    let root = doc.trailer.get(b"Root").ok()?.as_reference().ok()?;
    let form = doc.get_dictionary(root).ok()?.get(b"AcroForm").ok()?;
    deref_dict(doc, form)
}

fn kid_index(doc: &Document, holder: ObjectId, widget: ObjectId) -> usize {
    doc.get_dictionary(holder)
        .ok()
        .and_then(|d| d.get(b"Kids").ok()?.as_array().ok())
        .and_then(|k| k.iter().position(|o| o.as_reference().ok() == Some(widget)))
        .map_or(1, |i| i + 1)
}

fn build_button_appearance(
    doc: &mut Document,
    widget: ObjectId,
    chain: &[ObjectId],
    kind: FieldKind,
    size: [f32; 2],
) -> Result<()> {
    if doc.get_dictionary(widget).map_err(bad)?.has(b"AP") {
        return Ok(());
    }
    if kind == FieldKind::Push {
        let caption = doc
            .get_dictionary(widget)
            .ok()
            .and_then(|d| d.get(b"MK").ok())
            .and_then(|o| deref_dict(doc, o))
            .and_then(|mk| mk.get(b"CA").ok()?.as_str().ok())
            .map(decode)
            .unwrap_or_default();
        let text = text_appearance(&caption, size, font_size(doc, chain), false);
        let mut content = frame(size).into_bytes();
        content.extend(text.content);
        let ap = doc.add_object(Stream::new(text.dict, content));
        doc.get_dictionary_mut(widget)
            .map_err(bad)?
            .set("AP", dictionary! { "N" => ap });
        return Ok(());
    }
    let radio = kind == FieldKind::Radio;
    let holder = holder_of(doc, chain, widget);
    let on_name = if radio {
        format!("Opt{}", kid_index(doc, holder, widget)).into_bytes()
    } else {
        b"Yes".to_vec()
    };
    let checked = doc
        .get_dictionary(widget)
        .ok()
        .and_then(|d| d.get(b"AS").ok()?.as_name().ok())
        .is_some_and(|n| n != b"Off");
    let state = if checked {
        on_name.clone()
    } else {
        b"Off".to_vec()
    };
    let on = doc.add_object(button_stream(size, radio, true));
    let off = doc.add_object(button_stream(size, radio, false));
    let mut states = Dictionary::new();
    states.set(on_name, on);
    states.set("Off", off);
    let w = doc.get_dictionary_mut(widget).map_err(bad)?;
    w.set("AP", dictionary! { "N" => states });
    w.set("AS", Object::Name(state));
    Ok(())
}

fn build_appearances(doc: &mut Document) -> Result<()> {
    for widget in all_widgets(doc) {
        let chain = ancestors(doc, widget);
        let Some(kind) = kind_of(doc, &chain) else {
            continue;
        };
        let Some(size) = widget_size(doc, widget) else {
            continue;
        };
        match kind {
            FieldKind::Text | FieldKind::Choice => {
                let value = inherited(doc, &chain, b"V")
                    .and_then(|o| o.as_str().ok())
                    .map(decode)
                    .unwrap_or_default();
                set_text_appearance(doc, widget, &chain, &value, size)?;
            }
            FieldKind::Checkbox | FieldKind::Radio | FieldKind::Push => {
                build_button_appearance(doc, widget, &chain, kind, size)?;
            }
        }
    }
    Ok(())
}

/// REQ-FRM-190
/// Writes appearances for all fields and removes `/NeedAppearances`, when the AcroForm sets it.
pub(crate) fn settle(doc: &mut Document) -> Result<()> {
    if !need_appearances(doc) {
        return Ok(());
    }
    build_appearances(doc)?;
    let root = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(bad)?;
    let form = doc
        .get_dictionary(root)
        .map_err(bad)?
        .get(b"AcroForm")
        .and_then(Object::as_reference);
    match form {
        Ok(id) => doc
            .get_dictionary_mut(id)
            .map_err(bad)?
            .remove(b"NeedAppearances"),
        Err(_) => doc
            .get_dictionary_mut(root)
            .map_err(bad)?
            .get_mut(b"AcroForm")
            .and_then(Object::as_dict_mut)
            .map_err(bad)?
            .remove(b"NeedAppearances"),
    };
    Ok(())
}

/// O(1) fast-path for classic-xref single-revision PDFs: reads only the trailer and `/Root`
/// catalog object to prove that `/Encrypt`, `/AcroForm`, and `/PageLabels` are all absent.
fn fast_plain_catalog(bytes: &[u8]) -> bool {
    if !looks_complete_pdf(bytes) {
        return false;
    }
    let tail_start = bytes.len().saturating_sub(2048);
    let tail = &bytes[tail_start..];
    let Some(t_rel) = tail.windows(7).rposition(|w| w == b"trailer") else {
        return false;
    };
    let trailer_region = &tail[t_rel + 7..];
    let Some(s_rel) = trailer_region.windows(9).position(|w| w == b"startxref") else {
        return false;
    };
    let trailer = &trailer_region[..s_rel];
    if contains_bytes(trailer, b"/Encrypt") || contains_bytes(trailer, b"/Prev") {
        return false;
    }
    let root_id: u32 = {
        let Some(r_pos) = trailer.windows(5).position(|w| w == b"/Root") else {
            return false;
        };
        let after = &trailer[r_pos + 5..];
        let digits: String = after
            .iter()
            .skip_while(|b| b.is_ascii_whitespace())
            .take_while(|b| b.is_ascii_digit())
            .map(|&b| b as char)
            .collect();
        let Ok(id) = digits.parse() else {
            return false;
        };
        id
    };
    let xref_off: usize = {
        let digits: String = trailer_region[s_rel + 9..]
            .iter()
            .skip_while(|b| b.is_ascii_whitespace())
            .take_while(|b| b.is_ascii_digit())
            .map(|&b| b as char)
            .collect();
        let Ok(off) = digits.parse() else {
            return false;
        };
        off
    };
    let Some(xref) = bytes.get(xref_off..) else {
        return false;
    };
    if !xref.starts_with(b"xref") {
        return false;
    }
    let mut lines = xref.split(|&b| b == b'\n');
    let _ = lines.next(); // "xref"
    let header = lines.next().unwrap_or_default();
    let mut parts = header
        .split(|b| b.is_ascii_whitespace())
        .filter(|s| !s.is_empty());
    let (Some(first_b), Some(count_b)) = (parts.next(), parts.next()) else {
        return false;
    };
    let (Some(first), Some(count)) = (
        std::str::from_utf8(first_b)
            .ok()
            .and_then(|s| s.parse::<u32>().ok()),
        std::str::from_utf8(count_b)
            .ok()
            .and_then(|s| s.parse::<u32>().ok()),
    ) else {
        return false;
    };
    if root_id < first || root_id - first >= count {
        return false;
    }
    let Some(entry) = lines.nth((root_id - first) as usize) else {
        return false;
    };
    let Ok(entry_str) = std::str::from_utf8(entry) else {
        return false;
    };
    let mut entry_parts = entry_str.split_whitespace();
    let (Some(off_s), Some(_gen), Some(flag)) =
        (entry_parts.next(), entry_parts.next(), entry_parts.next())
    else {
        return false;
    };
    if flag != "n" {
        return false;
    }
    let Ok(obj_off) = off_s.parse::<usize>() else {
        return false;
    };
    let Some(obj_slice) = bytes.get(obj_off..) else {
        return false;
    };
    let obj_end = obj_slice
        .windows(6)
        .position(|w| w == b"endobj")
        .unwrap_or_else(|| obj_slice.len().min(4096));
    let catalog = &obj_slice[..obj_end.min(4096)];
    !contains_bytes(catalog, b"/AcroForm")
        && !contains_bytes(catalog, b"/PageLabels")
        && !contains_bytes(catalog, b"/XFA")
        && !contains_bytes(catalog, b"/NeedAppearances")
}

/// REQ-FRM-190
/// Returns the document with text and choice appearances built, when the AcroForm sets `/NeedAppearances`.
pub(crate) fn display_appearances(bytes: &[u8]) -> Option<Vec<u8>> {
    if fast_plain_catalog(bytes) {
        return None;
    }
    if !contains_bytes(bytes, b"/NeedAppearances") && !contains_bytes(bytes, b"/ObjStm") {
        return None;
    }
    let mut doc = Document::load_mem(bytes).ok()?;
    if doc.is_encrypted() || !need_appearances(&doc) {
        return None;
    }
    build_appearances(&mut doc).ok()?;
    save_doc(doc).ok()
}

pub(crate) struct Probe {
    pub xfa: bool,
    pub labels: bool,
    pub shown: Option<Vec<u8>>,
}

/// Reads XFA, page-label and `/NeedAppearances` state with one parse. Unreadable or encrypted files report labels as present.
pub(crate) fn probe(bytes: &[u8]) -> Probe {
    if fast_plain_catalog(bytes) {
        return Probe {
            xfa: false,
            labels: false,
            shown: None,
        };
    }
    let Ok(mut doc) = Document::load_mem(bytes) else {
        return Probe {
            xfa: false,
            labels: true,
            shown: None,
        };
    };
    let xfa = acroform(&doc).is_some_and(|f| f.has(b"XFA"));
    let encrypted = doc.is_encrypted();
    let labels = encrypted || doc.catalog().is_ok_and(|c| c.has(b"PageLabels"));
    let shown = (!encrypted && need_appearances(&doc))
        .then(|| {
            build_appearances(&mut doc)
                .ok()
                .and_then(|_| save_doc(doc).ok())
        })
        .flatten();
    Probe { xfa, labels, shown }
}

/// Sets every field to its default value (`DV`), or to empty when the field has no default.
pub fn reset(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut doc = load_editable(bytes)?;
    settle(&mut doc)?;
    for widget in all_widgets(&doc) {
        let chain = ancestors(&doc, widget);
        let Some(kind) = editable_kind(&doc, &chain) else {
            continue;
        };
        if matches!(kind, FieldKind::Text | FieldKind::Choice) {
            let text = inherited(&doc, &chain, b"DV")
                .and_then(|o| o.as_str().ok())
                .map(decode)
                .unwrap_or_default();
            set_value(&mut doc, widget, &text)?;
        } else {
            let on = inherited(&doc, &chain, b"DV")
                .and_then(|o| o.as_name().ok())
                .map(<[u8]>::to_vec)
                .unwrap_or_else(|| b"Off".to_vec());
            let state = if on_state(&doc, widget).as_deref() == Some(on.as_slice()) {
                on.clone()
            } else {
                b"Off".to_vec()
            };
            let holder = holder_of(&doc, &chain, widget);
            doc.get_dictionary_mut(holder)
                .map_err(bad)?
                .set("V", Object::Name(on));
            doc.get_dictionary_mut(widget)
                .map_err(bad)?
                .set("AS", Object::Name(state));
        }
    }
    save_doc(doc)
}

fn appearance(doc: &Document, widget: ObjectId) -> Option<(ObjectId, [f32; 6])> {
    let d = doc.get_dictionary(widget).ok()?;
    if d.get(b"F").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0) & FLAG_HIDDEN != 0 {
        return None;
    }
    let ap = deref_dict(doc, d.get(b"AP").ok()?)?;
    let n = ap.get(b"N").ok()?;
    let form = match doc.dereference(n).ok()?.1 {
        Object::Stream(_) => n.as_reference().ok()?,
        Object::Dictionary(states) => states
            .get(d.get(b"AS").ok()?.as_name().ok()?)
            .ok()?
            .as_reference()
            .ok()?,
        _ => return None,
    };
    let r = dict_rect(d, b"Rect")?;
    let bbox = dict_rect(&doc.get_object(form).ok()?.as_stream().ok()?.dict, b"BBox")?;
    let (bw, bh) = (bbox[2] - bbox[0], bbox[3] - bbox[1]);
    if bw == 0.0 || bh == 0.0 {
        return None;
    }
    let (sx, sy) = ((r[2] - r[0]) / bw, (r[3] - r[1]) / bh);
    Some((
        form,
        [sx, 0.0, 0.0, sy, r[0] - bbox[0] * sx, r[1] - bbox[1] * sy],
    ))
}

fn unique_field_xobject_name(xobjects: &Dictionary, form: ObjectId) -> String {
    let mut suffix = 0usize;
    loop {
        let candidate = if suffix == 0 {
            format!("AnnowltateFld{}", form.0)
        } else {
            format!("AnnowltateFld{}_{suffix}", form.0)
        };
        match xobjects.get(candidate.as_bytes()) {
            Err(_) => return candidate,
            Ok(existing) if *existing == Object::Reference(form) => return candidate,
            Ok(_) => suffix += 1,
        }
    }
}

/// Draws each widget appearance into its page content and removes all widgets and the form dictionary.
pub fn flatten(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut doc = load_editable(bytes)?;
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    for page in pages {
        let widgets = page_widgets(&doc, page);
        if widgets.is_empty() {
            continue;
        }
        let mut resources = page_resources(&doc, page)?;
        let mut xobjects = resource_subdict(&doc, &resources, b"XObject")?;
        let mut draws = String::new();
        for w in &widgets {
            if let Some((form, m)) = appearance(&doc, *w) {
                let name = unique_field_xobject_name(&xobjects, form);
                xobjects.set(name.as_bytes().to_vec(), form);
                draws.push_str(&format!(
                    "q {} cm /{name} Do Q\n",
                    m.map(|v| v.to_string()).join(" ")
                ));
            }
        }
        resources.set("XObject", xobjects);
        let kept: Vec<Object> = doc
            .get_dictionary(page)
            .ok()
            .and_then(|d| d.get(b"Annots").ok())
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_array().ok())
            .into_iter()
            .flatten()
            .filter(|o| !o.as_reference().is_ok_and(|r| widgets.contains(&r)))
            .cloned()
            .collect();
        append_page_content(&mut doc, page, draws.into_bytes())?;
        let page_dict = doc.get_dictionary_mut(page).map_err(bad)?;
        page_dict.set("Annots", kept);
        page_dict.set("Resources", resources);
    }
    let root = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(bad)?;
    doc.get_dictionary_mut(root)
        .map_err(bad)?
        .remove(b"AcroForm");
    doc.prune_objects();
    save_doc(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_doc() -> (Document, ObjectId) {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
            ),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        (doc, page)
    }

    fn add_widget(doc: &mut Document, page: ObjectId, dict: Dictionary) -> ObjectId {
        let id = doc.add_object(dict);
        let mut annots: Vec<Object> = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .and_then(|o| o.as_array())
            .cloned()
            .unwrap_or_default();
        annots.push(id.into());
        doc.get_dictionary_mut(page).unwrap().set("Annots", annots);
        id
    }

    fn appearance_widget(
        doc: &mut Document,
        page: ObjectId,
        bbox: Vec<Object>,
        rect: Vec<Object>,
    ) -> ObjectId {
        let form = doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => bbox },
            Vec::new(),
        ));
        add_widget(
            doc,
            page,
            dictionary! { "Type" => "Annot", "Subtype" => "Widget", "Rect" => rect, "AP" => dictionary! { "N" => form } },
        )
    }

    fn text(s: Stream) -> String {
        String::from_utf8(s.content).unwrap()
    }

    /// REQ-FRM-50
    #[test]
    fn text_appearance_uses_the_set_size_or_fits_the_box() {
        assert!(text(text_appearance("x", [100.0, 14.0], 12.0, false)).contains("/Helv 12 Tf"));
        assert!(text(text_appearance("x", [100.0, 14.0], 0.0, false)).contains("/Helv 10 Tf"));
        assert!(text(text_appearance("x", [100.0, 40.0], 0.0, false)).contains("/Helv 12 Tf"));
        assert!(text(text_appearance("x", [100.0, 8.0], 0.0, false)).contains("/Helv 6 Tf"));
    }

    /// REQ-FRM-50
    #[test]
    fn multiline_text_puts_each_wrapped_line_on_its_own_row() {
        let content = text(text_appearance("ab cd", [24.0, 40.0], 10.0, true));
        assert!(content.contains("Td (ab) Tj T* (cd) Tj ET Q EMC"));
    }

    #[test]
    fn wrap_breaks_a_line_only_when_it_exceeds_the_width() {
        assert_eq!(wrap("ab cd", 4), ["ab", "cd"]);
        assert_eq!(wrap("ab cd", 5), ["ab cd"]);
        assert_eq!(wrap("abcd", 4), ["abcd"]);
    }

    #[test]
    fn frame_strokes_the_box_inset_by_half_a_point() {
        assert_eq!(frame([20.0, 10.0]), "0.5 G 1 w 0.5 0.5 19 9 re S ");
    }

    #[test]
    fn font_size_reads_the_number_before_tf_in_the_default_appearance() {
        let mut doc = Document::with_version("1.5");
        let with_da =
            doc.add_object(dictionary! { "DA" => Object::string_literal("/Helv 12 Tf 0 g") });
        let without = doc.add_object(Dictionary::new());
        assert_eq!(font_size(&doc, &[with_da]), 12.0);
        assert_eq!(font_size(&doc, &[without]), 0.0);
    }

    #[test]
    fn widget_size_is_the_absolute_width_and_height_of_the_rect() {
        let mut doc = Document::with_version("1.5");
        let w = doc.add_object(
            dictionary! { "Rect" => vec![50.into(), 600.into(), 250.into(), 620.into()] },
        );
        let reversed = doc.add_object(
            dictionary! { "Rect" => vec![250.into(), 620.into(), 50.into(), 600.into()] },
        );
        assert_eq!(widget_size(&doc, w), Some([200.0, 20.0]));
        assert_eq!(widget_size(&doc, reversed), Some([200.0, 20.0]));
    }

    #[test]
    fn page_fields_reports_the_rect_from_the_top_left() {
        let (mut doc, page) = page_doc();
        add_widget(
            &mut doc,
            page,
            dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal("name"), "Rect" => vec![50.into(), 600.into(), 250.into(), 620.into()] },
        );
        let fields = page_fields(&doc, page).unwrap();
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].name, "name");
        assert_eq!(fields[0].rect, [50.0, 172.0, 200.0, 20.0]);
    }

    #[test]
    fn ancestors_stops_at_a_cycle_and_at_depth_33() {
        let mut doc = Document::with_version("1.5");
        let a = doc.new_object_id();
        let w = doc.add_object(dictionary! { "Parent" => a });
        doc.objects
            .insert(a, Object::Dictionary(dictionary! { "Parent" => a }));
        assert_eq!(ancestors(&doc, w), vec![w, a]);
        let chain: Vec<ObjectId> = (0..40).map(|_| doc.new_object_id()).collect();
        for pair in chain.windows(2) {
            doc.objects.insert(
                pair[0],
                Object::Dictionary(dictionary! { "Parent" => pair[1] }),
            );
        }
        doc.objects
            .insert(chain[39], Object::Dictionary(Dictionary::new()));
        assert_eq!(ancestors(&doc, chain[0]).len(), 33);
    }

    #[test]
    fn kid_index_numbers_the_widget_among_its_holder_kids_from_one() {
        let mut doc = Document::with_version("1.5");
        let a = doc.add_object(Dictionary::new());
        let b = doc.add_object(Dictionary::new());
        let other = doc.add_object(Dictionary::new());
        let holder = doc.add_object(dictionary! { "Kids" => vec![a.into(), b.into()] });
        assert_eq!(kid_index(&doc, holder, a), 1);
        assert_eq!(kid_index(&doc, holder, b), 2);
        assert_eq!(kid_index(&doc, holder, other), 1);
    }

    #[test]
    fn kind_of_distinguishes_push_buttons_from_checkboxes_and_text() {
        let mut doc = Document::with_version("1.5");
        let push = doc.add_object(dictionary! { "FT" => "Btn", "Ff" => 1 << 16 });
        let check = doc.add_object(dictionary! { "FT" => "Btn", "Ff" => 0 });
        let text = doc.add_object(dictionary! { "FT" => "Tx", "Ff" => 1 << 16 });
        assert_eq!(kind_of(&doc, &[push]), Some(FieldKind::Push));
        assert_eq!(kind_of(&doc, &[check]), Some(FieldKind::Checkbox));
        assert_eq!(kind_of(&doc, &[text]), Some(FieldKind::Text));
        assert_eq!(editable_kind(&doc, &[push]), None);
    }

    /// REQ-FRM-20
    #[test]
    fn button_appearances_keep_checkbox_states() {
        let (mut doc, page) = page_doc();
        let on = add_widget(
            &mut doc,
            page,
            dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Btn", "AS" => "Yes", "Rect" => vec![50.into(), 500.into(), 70.into(), 520.into()] },
        );
        let off = add_widget(
            &mut doc,
            page,
            dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Btn", "AS" => "Off", "Rect" => vec![50.into(), 450.into(), 70.into(), 470.into()] },
        );
        build_appearances(&mut doc).unwrap();
        let state = |id: ObjectId| {
            doc.get_dictionary(id)
                .unwrap()
                .get(b"AS")
                .unwrap()
                .as_name()
                .unwrap()
                .to_vec()
        };
        assert_eq!(state(on), b"Yes");
        assert_eq!(state(off), b"Off");
    }

    /// REQ-FRM-190
    #[test]
    fn display_appearances_is_none_without_need_appearances() {
        let (doc, _) = page_doc();
        let bytes = save_doc(doc).unwrap();
        assert!(display_appearances(&bytes).is_none());
    }

    /// REQ-FRM-80
    #[test]
    fn appearance_maps_the_bbox_onto_the_widget_rect() {
        let (mut doc, page) = page_doc();
        let w = appearance_widget(
            &mut doc,
            page,
            vec![10.into(), 20.into(), 60.into(), 120.into()],
            vec![100.into(), 200.into(), 300.into(), 250.into()],
        );
        let (_, m) = appearance(&doc, w).unwrap();
        assert_eq!(m, [4.0, 0.0, 0.0, 0.5, 60.0, 190.0]);
    }

    /// REQ-FRM-80
    #[test]
    fn appearance_is_none_for_a_flat_bbox_or_a_short_rect() {
        let (mut doc, page) = page_doc();
        let flat = appearance_widget(
            &mut doc,
            page,
            vec![10.into(), 20.into(), 10.into(), 120.into()],
            vec![100.into(), 200.into(), 300.into(), 250.into()],
        );
        let short = appearance_widget(
            &mut doc,
            page,
            vec![10.into(), 20.into(), 60.into(), 120.into()],
            vec![100.into(), 200.into(), 300.into()],
        );
        assert!(appearance(&doc, flat).is_none());
        assert!(appearance(&doc, short).is_none());
    }

    /// REQ-FRM-80
    #[test]
    fn flatten_keeps_existing_xobjects_in_a_direct_or_indirect_dictionary() {
        for indirect in [false, true] {
            let (mut doc, page) = page_doc();
            let keep = doc.add_object(Stream::new(
                dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()] },
                Vec::new(),
            ));
            let xobjects: Object = if indirect {
                doc.add_object(dictionary! { "Keep" => keep }).into()
            } else {
                dictionary! { "Keep" => keep }.into()
            };
            doc.get_dictionary_mut(page)
                .unwrap()
                .set("Resources", dictionary! { "XObject" => xobjects });
            appearance_widget(
                &mut doc,
                page,
                vec![0.into(), 0.into(), 50.into(), 20.into()],
                vec![10.into(), 10.into(), 60.into(), 30.into()],
            );
            let flat = Document::load_mem(&flatten(&save_doc(doc).unwrap()).unwrap()).unwrap();
            let page = *flat.get_pages().get(&1).unwrap();
            let resources = flat
                .get_dictionary(page)
                .unwrap()
                .get(b"Resources")
                .unwrap()
                .as_dict()
                .unwrap();
            let names = resources.get(b"XObject").unwrap().as_dict().unwrap();
            assert!(names.has(b"Keep"));
            assert!(names.iter().any(|(k, _)| k.starts_with(b"AnnowltateFld")));
        }
    }

    /// REQ-FRM-80: flattening never overwrites an existing XObject whose name collides with AnnowltateFld<id>.
    #[test]
    fn flatten_avoids_xobject_name_collision() {
        let (mut doc, page) = page_doc();
        let w = appearance_widget(
            &mut doc,
            page,
            vec![0.into(), 0.into(), 50.into(), 20.into()],
            vec![10.into(), 10.into(), 60.into(), 30.into()],
        );
        let form = appearance(&doc, w).unwrap().0;
        let colliding = format!("AnnowltateFld{}", form.0);
        let existing = doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()] },
            Vec::new(),
        ));
        doc.get_dictionary_mut(page).unwrap().set(
            "Resources",
            dictionary! { "XObject" => dictionary! { colliding.clone() => existing } },
        );
        let flat = Document::load_mem(&flatten(&save_doc(doc).unwrap()).unwrap()).unwrap();
        let page = *flat.get_pages().get(&1).unwrap();
        let names = flat
            .get_dictionary(page)
            .unwrap()
            .get(b"Resources")
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"XObject")
            .unwrap()
            .as_dict()
            .unwrap();
        assert_eq!(
            names.get(colliding.as_bytes()).unwrap(),
            &Object::Reference(existing)
        );
        assert!(names.has(format!("{colliding}_1").as_bytes()));
    }
}
