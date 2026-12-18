use crate::annots::{escape, geometry, num, page_contents, page_resources, pdf_string};
use crate::meta::{decode, encode};
use annowltate_domain::{DomainError, Result};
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

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

const FT_BTN_RADIO: i64 = 1 << 15;
const FT_BTN_PUSH: i64 = 1 << 16;
const FT_TX_MULTILINE: i64 = 1 << 12;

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

fn kind_of(doc: &Document, chain: &[ObjectId]) -> Option<&'static str> {
    let ft = inherited(doc, chain, b"FT")?.as_name().ok()?;
    let flags = inherited(doc, chain, b"Ff")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    match ft {
        b"Tx" => Some("text"),
        b"Btn" if flags & FT_BTN_PUSH != 0 => None,
        b"Btn" if flags & FT_BTN_RADIO != 0 => Some("radio"),
        b"Btn" => Some("checkbox"),
        b"Ch" => Some("choice"),
        _ => None,
    }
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

fn on_state(doc: &Document, widget: ObjectId) -> Option<Vec<u8>> {
    let ap = doc.get_dictionary(widget).ok()?.get(b"AP").ok()?;
    let ap = doc.dereference(ap).ok()?.1.as_dict().ok()?;
    let n = doc.dereference(ap.get(b"N").ok()?).ok()?.1.as_dict().ok()?;
    n.iter().map(|(k, _)| k.clone()).find(|k| k != b"Off")
}

/// Lists the text and checkbox fields on a page. Rects are `[x, y, w, h]` from the top-left, in points.
pub fn fields(bytes: &[u8], page: u32) -> Result<Vec<Field>> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let page_id = *doc
        .get_pages()
        .get(&(page.saturating_add(1)))
        .ok_or(DomainError::PageOutOfRange)?;
    page_fields(&doc, page_id)
}

/// Lists the fields of every page, in page order, from one parse of the document.
pub fn all_fields(bytes: &[u8]) -> Result<Vec<Vec<Field>>> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    doc.get_pages()
        .into_values()
        .map(|id| page_fields(&doc, id))
        .collect()
}

fn page_fields(doc: &Document, page_id: ObjectId) -> Result<Vec<Field>> {
    let g = geometry(doc, page_id)?;
    let tabs = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Tabs").ok()?.as_name().ok())
        .unwrap_or(b"R");
    let mut out = Vec::new();
    for w in page_widgets(doc, page_id) {
        let chain = ancestors(doc, w);
        let Some(kind) = kind_of(doc, &chain) else {
            continue;
        };
        let Ok(d) = doc.get_dictionary(w) else {
            continue;
        };
        let r: Vec<f32> = d
            .get(b"Rect")
            .ok()
            .and_then(|o| o.as_array().ok())
            .map(|a| a.iter().filter_map(num).collect())
            .unwrap_or_default();
        if r.len() != 4 {
            continue;
        }
        let (a, b) = (g.unmap(r[0], r[1]), g.unmap(r[2], r[3]));
        let (x, y) = (a.0.min(b.0), a.1.min(b.1));
        let value = inherited(doc, &chain, b"V")
            .and_then(|o| o.as_str().ok())
            .map(decode)
            .unwrap_or_default();
        let checked = matches!(kind, "checkbox" | "radio")
            && d.get(b"AS")
                .ok()
                .and_then(|o| o.as_name().ok())
                .is_some_and(|n| n != b"Off");
        out.push(Field {
            id: w.0,
            kind,
            name: full_name(doc, &chain),
            value: if matches!(kind, "text" | "choice") {
                value
            } else {
                String::new()
            },
            checked,
            multiline: kind == "text" && multiline(doc, &chain),
            rect: [x, y, (a.0 - b.0).abs(), (a.1 - b.1).abs()],
            options: if kind == "choice" {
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
    let font = dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" };
    Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), size[0].into(), size[1].into()],
            "Resources" => dictionary! { "Font" => dictionary! { "Helv" => font } },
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

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    const K: f32 = 0.5523;
    format!(
        "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c h",
        cx + rx,
        cy,
        cx + rx,
        cy + K * ry,
        cx + K * rx,
        cy + ry,
        cx,
        cy + ry,
        cx - K * rx,
        cy + ry,
        cx - rx,
        cy + K * ry,
        cx - rx,
        cy,
        cx - rx,
        cy - K * ry,
        cx - K * rx,
        cy - ry,
        cx,
        cy - ry,
        cx + K * rx,
        cy - ry,
        cx + rx,
        cy - K * ry,
        cx + rx,
        cy,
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
        .map(|da| String::from_utf8_lossy(da).into_owned())
        .and_then(|da| {
            let t: Vec<&str> = da.split_whitespace().collect();
            let i = t.iter().position(|w| *w == "Tf")?;
            t.get(i.checked_sub(1)?)?.parse().ok()
        })
        .unwrap_or(0.0)
}

/// Sets a text or choice field to `value`, selects a radio button or sets a checkbox to checked when `value` is non-empty.
fn load_editable(bytes: &[u8]) -> Result<Document> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    Ok(doc)
}

fn save(mut doc: Document) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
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
    save(doc)
}

fn widget_size(doc: &Document, widget: ObjectId) -> Option<[f32; 2]> {
    let rect: Vec<f32> = doc
        .get_dictionary(widget)
        .ok()?
        .get(b"Rect")
        .ok()?
        .as_array()
        .ok()?
        .iter()
        .filter_map(num)
        .collect();
    (rect.len() == 4).then(|| [(rect[2] - rect[0]).abs(), (rect[3] - rect[1]).abs()])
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
    let kind = kind_of(doc, &chain).ok_or_else(|| bad("unsupported field"))?;
    let holder = holder_of(doc, &chain, widget);
    if matches!(kind, "text" | "choice") {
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
    } else if kind == "radio" {
        let own = on_state(doc, widget).ok_or_else(|| bad("radio without on state"))?;
        let chosen = if value.is_empty() {
            b"Off".to_vec()
        } else {
            own
        };
        select_state(doc, holder, widget, chosen)?;
    } else {
        let name = if value.is_empty() {
            b"Off".to_vec()
        } else {
            on_state(doc, widget).ok_or_else(|| bad("checkbox without on state"))?
        };
        select_state(doc, holder, widget, name)?;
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
    doc.dereference(form).ok()?.1.as_dict().ok()
}

fn build_text_appearances(doc: &mut Document) -> Result<()> {
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let widgets: Vec<ObjectId> = {
        let d: &Document = doc;
        pages.iter().flat_map(|p| page_widgets(d, *p)).collect()
    };
    for widget in widgets {
        let chain = ancestors(doc, widget);
        let Some(kind) = kind_of(doc, &chain) else {
            continue;
        };
        let Some(size) = widget_size(doc, widget) else {
            continue;
        };
        if !matches!(kind, "text" | "choice") {
            continue;
        }
        let value = inherited(doc, &chain, b"V")
            .and_then(|o| o.as_str().ok())
            .map(decode)
            .unwrap_or_default();
        set_text_appearance(doc, widget, &chain, &value, size)?;
    }
    Ok(())
}

fn is_push(doc: &Document, chain: &[ObjectId]) -> bool {
    inherited(doc, chain, b"FT").and_then(|o| o.as_name().ok()) == Some(b"Btn")
        && inherited(doc, chain, b"Ff")
            .and_then(|o| o.as_i64().ok())
            .is_some_and(|f| f & FT_BTN_PUSH != 0)
}

fn kid_index(doc: &Document, holder: ObjectId, widget: ObjectId) -> usize {
    doc.get_dictionary(holder)
        .ok()
        .and_then(|d| d.get(b"Kids").ok()?.as_array().ok())
        .and_then(|k| k.iter().position(|o| o.as_reference().ok() == Some(widget)))
        .map_or(1, |i| i + 1)
}

fn build_button_appearances(doc: &mut Document) -> Result<()> {
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let widgets: Vec<ObjectId> = {
        let d: &Document = doc;
        pages.iter().flat_map(|p| page_widgets(d, *p)).collect()
    };
    for widget in widgets {
        let chain = ancestors(doc, widget);
        let kind = match kind_of(doc, &chain) {
            Some(k @ ("checkbox" | "radio")) => k,
            _ if is_push(doc, &chain) => "push",
            _ => continue,
        };
        let Some(size) = widget_size(doc, widget) else {
            continue;
        };
        if doc.get_dictionary(widget).map_err(bad)?.has(b"AP") {
            continue;
        }
        if kind == "push" {
            let caption = doc
                .get_dictionary(widget)
                .ok()
                .and_then(|d| d.get(b"MK").ok())
                .and_then(|o| doc.dereference(o).ok())
                .and_then(|(_, o)| o.as_dict().ok())
                .and_then(|mk| mk.get(b"CA").ok()?.as_str().ok())
                .map(decode)
                .unwrap_or_default();
            let text = text_appearance(&caption, size, font_size(doc, &chain), false);
            let mut content = frame(size).into_bytes();
            content.extend(text.content);
            let ap = doc.add_object(Stream::new(text.dict, content));
            doc.get_dictionary_mut(widget)
                .map_err(bad)?
                .set("AP", dictionary! { "N" => ap });
            continue;
        }
        let radio = kind == "radio";
        let holder = holder_of(doc, &chain, widget);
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
    }
    Ok(())
}

fn build_appearances(doc: &mut Document) -> Result<()> {
    build_text_appearances(doc)?;
    build_button_appearances(doc)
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

/// REQ-FRM-190
/// Returns the document with text and choice appearances built, when the AcroForm sets `/NeedAppearances`.
pub fn display_appearances(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).ok()?;
    if doc.is_encrypted() || !need_appearances(&doc) {
        return None;
    }
    build_appearances(&mut doc).ok()?;
    save(doc).ok()
}

pub struct Probe {
    pub xfa: bool,
    pub labels: bool,
    pub shown: Option<Vec<u8>>,
}

/// Reads XFA, page-label and `/NeedAppearances` state with one parse. Unreadable or encrypted files report labels as present.
pub fn probe(bytes: &[u8]) -> Probe {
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
                .and_then(|_| save(doc).ok())
        })
        .flatten();
    Probe { xfa, labels, shown }
}

pub fn has_xfa(bytes: &[u8]) -> bool {
    Document::load_mem(bytes).is_ok_and(|doc| acroform(&doc).is_some_and(|f| f.has(b"XFA")))
}

/// Sets every field to its default value (`DV`), or to empty when the field has no default.
pub fn reset(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut doc = load_editable(bytes)?;
    settle(&mut doc)?;
    let widgets: Vec<ObjectId> = doc
        .get_pages()
        .values()
        .flat_map(|p| page_widgets(&doc, *p))
        .collect();
    for widget in widgets {
        let chain = ancestors(&doc, widget);
        let Some(kind) = kind_of(&doc, &chain) else {
            continue;
        };
        if matches!(kind, "text" | "choice") {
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
    save(doc)
}

const FLAG_HIDDEN: i64 = 2;

fn appearance(doc: &Document, widget: ObjectId) -> Option<(ObjectId, [f32; 6])> {
    let d = doc.get_dictionary(widget).ok()?;
    if d.get(b"F").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0) & FLAG_HIDDEN != 0 {
        return None;
    }
    let ap = doc.dereference(d.get(b"AP").ok()?).ok()?.1.as_dict().ok()?;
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
    let r: Vec<f32> = d
        .get(b"Rect")
        .ok()?
        .as_array()
        .ok()?
        .iter()
        .filter_map(num)
        .collect();
    let bbox: Vec<f32> = doc
        .get_object(form)
        .ok()?
        .as_stream()
        .ok()?
        .dict
        .get(b"BBox")
        .ok()?
        .as_array()
        .ok()?
        .iter()
        .filter_map(num)
        .collect();
    if r.len() != 4 || bbox.len() != 4 {
        return None;
    }
    let (x0, y0, x1, y1) = (
        r[0].min(r[2]),
        r[1].min(r[3]),
        r[0].max(r[2]),
        r[1].max(r[3]),
    );
    let (bx0, by0) = (bbox[0].min(bbox[2]), bbox[1].min(bbox[3]));
    let (bw, bh) = ((bbox[2] - bbox[0]).abs(), (bbox[3] - bbox[1]).abs());
    if bw == 0.0 || bh == 0.0 {
        return None;
    }
    let (sx, sy) = ((x1 - x0) / bw, (y1 - y0) / bh);
    Some((form, [sx, 0.0, 0.0, sy, x0 - bx0 * sx, y0 - by0 * sy]))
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
        let mut xobjects = match resources.get(b"XObject") {
            Ok(Object::Dictionary(d)) => d.clone(),
            Ok(Object::Reference(r)) => doc.get_dictionary(*r).map_err(bad)?.clone(),
            _ => Dictionary::new(),
        };
        let mut draws = String::new();
        for w in &widgets {
            if let Some((form, m)) = appearance(&doc, *w) {
                let name = format!("AnnowltateFld{}", form.0);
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
        let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
        let body = doc.add_object(Stream::new(
            Dictionary::new(),
            format!("\nQ\n{draws}").into_bytes(),
        ));
        let mut contents: Vec<Object> = vec![open.into()];
        contents.extend(page_contents(&doc, doc.get_dictionary(page).map_err(bad)?));
        contents.push(body.into());
        let page_dict = doc.get_dictionary_mut(page).map_err(bad)?;
        page_dict.set("Contents", contents);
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
    save(doc)
}
