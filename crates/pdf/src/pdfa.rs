use crate::meta::{decode, encode, info_id};
use crate::redact::MAX_CONTENT;
use annowltate_domain::{DomainError, PdfaBlocker, Result};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

type Found = BTreeSet<(Option<u32>, &'static str, String, bool)>;

const ACTIONS: [&[u8]; 9] = [
    b"Sound",
    b"Movie",
    b"ResetForm",
    b"ImportData",
    b"Hide",
    b"SetOCGState",
    b"Rendition",
    b"Trans",
    b"GoTo3DView",
];
const NAMED: [&[u8]; 4] = [b"NextPage", b"PrevPage", b"FirstPage", b"LastPage"];
const ANNOTS: [&[u8]; 5] = [b"3D", b"Sound", b"Screen", b"Movie", b"RichMedia"];

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

fn name<'a>(d: &'a Dictionary, key: &[u8]) -> Option<&'a [u8]> {
    d.get(key).ok()?.as_name().ok()
}

fn action_code(d: &Dictionary) -> Option<&'static str> {
    match name(d, b"S")? {
        b"JavaScript" => Some("javascript"),
        b"Launch" => Some("launch"),
        b"Named" if name(d, b"N").is_some_and(|n| NAMED.contains(&n)) => None,
        b"Named" => Some("action"),
        s if ACTIONS.contains(&s) => Some("action"),
        _ => None,
    }
}

fn bad_action(v: &Object, actions: &HashMap<ObjectId, &'static str>) -> Option<&'static str> {
    match v {
        Object::Reference(id) => actions.get(id).copied(),
        Object::Dictionary(d) => action_code(d),
        Object::Array(a) => a.iter().find_map(|v| bad_action(v, actions)),
        _ => None,
    }
}

fn walk<'a, F: FnMut(&'a Dictionary)>(obj: &'a Object, f: &mut F) {
    let d = match obj {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &s.dict,
        Object::Array(a) => return a.iter().for_each(|v| walk(v, f)),
        _ => return,
    };
    f(d);
    d.iter().for_each(|(_, v)| walk(v, f));
}

fn walk_mut<F: FnMut(&mut Dictionary)>(obj: &mut Object, f: &mut F) {
    let d = match obj {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &mut s.dict,
        Object::Array(a) => return a.iter_mut().for_each(|v| walk_mut(v, f)),
        _ => return,
    };
    f(d);
    d.iter_mut().for_each(|(_, v)| walk_mut(v, f));
}

fn is_cmyk(v: &Object) -> bool {
    match v {
        Object::Name(n) => n == b"DeviceCMYK",
        Object::Array(a) => a
            .iter()
            .any(|v| matches!(v, Object::Name(n) if n == b"DeviceCMYK")),
        _ => false,
    }
}

fn cmyk_ops(ops: &[Operation]) -> bool {
    ops.iter().any(|op| match op.operator.as_str() {
        "k" | "K" => true,
        "cs" | "CS" => op.operands.first().is_some_and(is_cmyk),
        _ => false,
    })
}

fn deref_dict<'a>(doc: &'a Document, v: &'a Object) -> Option<&'a Dictionary> {
    doc.dereference(v).ok()?.1.as_dict().ok()
}

fn page_map(doc: &Document) -> HashMap<ObjectId, u32> {
    let mut map = HashMap::new();
    let refs = |o: &Object| -> Vec<ObjectId> {
        match doc.dereference(o).map(|(_, o)| o) {
            Ok(Object::Array(a)) => a.iter().filter_map(|v| v.as_reference().ok()).collect(),
            Ok(Object::Dictionary(d)) => d
                .iter()
                .filter_map(|(_, v)| v.as_reference().ok())
                .collect(),
            _ => Vec::new(),
        }
    };
    for (n, pid) in doc.get_pages() {
        let page = n - 1;
        map.entry(pid).or_insert(page);
        let Ok(dict) = doc.get_dictionary(pid) else {
            continue;
        };
        if let Ok(annots) = dict.get(b"Annots") {
            for id in refs(annots) {
                map.entry(id).or_insert(page);
            }
        }
        let Ok((own, inherited)) = doc.get_page_resources(pid) else {
            continue;
        };
        let res = own.into_iter().chain(
            inherited
                .iter()
                .filter_map(|id| doc.get_dictionary(*id).ok()),
        );
        for fonts in res.filter_map(|r| r.get(b"Font").ok()) {
            for id in refs(fonts) {
                map.entry(id).or_insert(page);
                let descendants = doc
                    .get_dictionary(id)
                    .and_then(|f| f.get(b"DescendantFonts"));
                for d in descendants.map(refs).unwrap_or_default() {
                    map.entry(d).or_insert(page);
                }
            }
        }
    }
    map
}

fn inspect(doc: &Document, d: &Dictionary, page: Option<u32>, found: &mut Found, unicode: bool) {
    let mut hard = |code: &'static str, detail: &[u8]| {
        found.insert((
            page,
            code,
            String::from_utf8_lossy(detail).into_owned(),
            false,
        ));
    };
    let subtype = name(d, b"Subtype").unwrap_or_default();
    if name(d, b"Type") == Some(b"Font") && subtype != b"Type0" && subtype != b"Type3" {
        let embedded = d
            .get(b"FontDescriptor")
            .ok()
            .and_then(|o| deref_dict(doc, o))
            .is_some_and(|fd| {
                [&b"FontFile"[..], b"FontFile2", b"FontFile3"]
                    .iter()
                    .any(|k| fd.has(k))
            });
        if !embedded {
            hard(
                "font_not_embedded",
                name(d, b"BaseFont").unwrap_or_default(),
            );
        }
    }
    if d.has(b"Rect") && !subtype.is_empty() {
        let rect: Vec<f32> = d
            .get(b"Rect")
            .and_then(Object::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_float().ok()).collect())
            .unwrap_or_default();
        let empty = rect.len() == 4 && rect[0] == rect[2] && rect[1] == rect[3];
        let normal = d
            .get(b"AP")
            .ok()
            .and_then(|o| deref_dict(doc, o))
            .is_some_and(|ap| ap.has(b"N"));
        if ANNOTS.contains(&subtype) {
            hard("annotation_type", subtype);
        } else if !normal && !empty && subtype != b"Popup" && subtype != b"Link" {
            hard("annotation_appearance", subtype);
        }
    }
    if unicode
        && name(d, b"Type") == Some(b"Font")
        && subtype != b"CIDFontType0"
        && subtype != b"CIDFontType2"
        && !d.has(b"ToUnicode")
    {
        hard("unicode_mapping", name(d, b"BaseFont").unwrap_or_default());
    }
    if d.has(b"XFA") {
        hard("xfa", b"");
    }
    if subtype == b"PS" || name(d, b"Subtype2") == Some(b"PS") {
        hard("postscript", b"");
    }
    if d.has(b"TR")
        || d.get(b"TR2")
            .is_ok_and(|v| v.as_name().ok() != Some(b"Default"))
    {
        hard("transfer_function", b"");
    }
    let lzw = |v: &Object| matches!(v, Object::Name(n) if n == b"LZWDecode");
    if d.get(b"Filter")
        .is_ok_and(|f| lzw(f) || f.as_array().is_ok_and(|a| a.iter().any(lzw)))
    {
        hard("lzw", b"");
    }
    if d.has(b"EF") || d.has(b"EmbeddedFiles") {
        hard("embedded_file", b"");
    }
    if d.has(b"OCProperties") {
        hard("optional_content", b"");
    }
    if d.iter().any(|(k, v)| k != b"Alternate" && is_cmyk(v)) {
        hard("cmyk", b"");
    }
}

fn strip_states(ap: &mut Dictionary) -> bool {
    let d = ap.remove(b"D").is_some();
    ap.remove(b"R").is_some() || d
}

fn repair(
    d: &mut Dictionary,
    actions: &HashMap<ObjectId, &'static str>,
    fix: &mut impl FnMut(&'static str),
) {
    for key in [&b"A"[..], b"OpenAction", b"Next"] {
        if let Some(code) = d.get(key).ok().and_then(|v| bad_action(v, actions)) {
            d.remove(key);
            fix(code);
        }
    }
    if d.remove(b"AA").is_some() {
        fix("additional_actions");
    }
    if d.remove(b"JavaScript").is_some() {
        fix("javascript");
    }
    if d.has(b"Rect") && name(d, b"Subtype").is_some_and(|s| s != b"Popup") {
        let flags = d.get(b"F").and_then(Object::as_i64).unwrap_or(0);
        let wanted = (flags | 4) & !(1 | 2 | 32 | 256);
        if wanted != flags {
            d.set("F", wanted);
            fix("annotation_flags");
        }
    }
    if let Ok(Object::Dictionary(ap)) = d.get_mut(b"AP") {
        if strip_states(ap) {
            fix("appearance_states");
        }
    }
    if d.get(b"NeedAppearances")
        .and_then(Object::as_bool)
        .unwrap_or(false)
    {
        d.remove(b"NeedAppearances");
        fix("need_appearances");
    }
    if d.get(b"Interpolate")
        .and_then(Object::as_bool)
        .unwrap_or(false)
    {
        d.set("Interpolate", false);
        fix("interpolate");
    }
}

fn is_hidden(d: &Dictionary) -> bool {
    d.has(b"Rect")
        && name(d, b"Subtype").is_some_and(|s| s != b"Popup")
        && d.get(b"F")
            .and_then(Object::as_i64)
            .is_ok_and(|f| f & (2 | 32) != 0)
}

/// REQ-PDA-50
fn fix(doc: &mut Document, unicode: bool) -> Vec<PdfaBlocker> {
    let mut found = Found::new();
    if doc.is_encrypted() {
        found.insert((None, "password", String::new(), false));
        return finish(found);
    }
    if doc.was_encrypted() {
        doc.encryption_state = None;
        found.insert((None, "encryption", String::new(), true));
    }
    if crate::forms::settle(doc).is_err() {
        found.insert((None, "need_appearances", String::new(), false));
    }
    let pages = page_map(doc);
    let mut actions = HashMap::new();
    let mut appearances = HashSet::new();
    for (n, pid) in doc.get_pages() {
        match doc
            .get_page_content_with_limit(pid, MAX_CONTENT)
            .and_then(|c| Content::decode(&c))
        {
            Ok(c) if cmyk_ops(&c.operations) => {
                found.insert((Some(n - 1), "cmyk", String::new(), false));
            }
            Ok(_) => {}
            Err(_) => {
                found.insert((Some(n - 1), "content", String::new(), false));
            }
        }
    }
    for (id, obj) in &doc.objects {
        let page = pages.get(id).copied();
        if let Some(code) = obj.as_dict().ok().and_then(action_code) {
            actions.insert(*id, code);
        }
        if let Some(s) = obj
            .as_stream()
            .ok()
            .filter(|s| name(&s.dict, b"Subtype") == Some(b"Form"))
        {
            match s
                .get_plain_content_with_limit(MAX_CONTENT)
                .map(|c| Content::decode(&c))
            {
                Ok(Ok(c)) if cmyk_ops(&c.operations) => {
                    found.insert((page, "cmyk", String::new(), false));
                }
                Ok(Ok(_)) => {}
                _ => {
                    found.insert((page, "content", String::new(), false));
                }
            }
        }
        walk(obj, &mut |d| {
            if let Ok(ap) = d.get(b"AP").and_then(Object::as_reference) {
                appearances.insert(ap);
            }
            inspect(doc, d, page, &mut found, unicode)
        });
    }
    let hidden: HashSet<ObjectId> = doc
        .objects
        .iter()
        .filter(|(_, obj)| obj.as_dict().is_ok_and(is_hidden))
        .map(|(id, _)| *id)
        .collect();
    for id in &hidden {
        found.insert((
            pages.get(id).copied(),
            "annotation_flags",
            String::new(),
            true,
        ));
    }
    crate::pages::purge(doc, hidden, &HashSet::new());
    for (id, obj) in doc.objects.iter_mut() {
        let page = pages.get(id).copied();
        let mut fix = |code: &'static str| {
            found.insert((page, code, String::new(), true));
        };
        if let (true, Object::Dictionary(ap)) = (appearances.contains(id), &mut *obj) {
            if strip_states(ap) {
                fix("appearance_states");
            }
        }
        walk_mut(obj, &mut |d| repair(d, &actions, &mut fix));
    }
    finish(found)
}

fn finish(found: Found) -> Vec<PdfaBlocker> {
    found
        .into_iter()
        .map(|(page, code, detail, removable)| PdfaBlocker {
            page,
            code: code.into(),
            detail,
            removable,
        })
        .collect()
}

/// Lists every item that stops PDF/A-2b, or PDF/A-2u when `unicode` is set.
/// `removable` items are fixed by [`convert`].
pub fn check(bytes: &[u8], unicode: bool) -> Result<Vec<PdfaBlocker>> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    doc.prune_objects();
    Ok(fix(&mut doc, unicode))
}

/// REQ-PDA-40
/// Converts to PDF/A-2b, or PDF/A-2u when `unicode` is set, and returns the new file with the codes of removed items.
/// Fails with [`DomainError::PdfaBlocked`] while an item cannot be removed.
pub fn convert(bytes: &[u8], unicode: bool) -> Result<(Vec<u8>, Vec<String>)> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    doc.prune_objects();
    let found = fix(&mut doc, unicode);
    let hard: BTreeSet<&str> = found
        .iter()
        .filter(|b| !b.removable)
        .map(|b| b.code.as_str())
        .collect();
    if !hard.is_empty() {
        return Err(DomainError::PdfaBlocked(
            hard.into_iter().collect::<Vec<_>>().join(","),
        ));
    }
    let removed: BTreeSet<String> = found.into_iter().map(|b| b.code).collect();
    let xmp = xmp(&mut doc, unicode);
    let metadata = doc.add_object(
        Stream::new(
            dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
            xmp.into_bytes(),
        )
        .with_compression(false),
    );
    let mut icc = Stream::new(dictionary! { "N" => 3 }, srgb_icc());
    icc.compress().map_err(bad)?;
    let profile = doc.add_object(icc);
    let srgb = Object::string_literal("sRGB IEC61966-2.1");
    let intent = doc.add_object(dictionary! {
        "Type" => "OutputIntent",
        "S" => "GTS_PDFA1",
        "OutputConditionIdentifier" => srgb.clone(),
        "Info" => srgb,
        "DestOutputProfile" => profile,
    });
    let catalog = doc.catalog_mut().map_err(bad)?;
    catalog.set("Metadata", metadata);
    catalog.set("OutputIntents", vec![intent.into()]);
    catalog.remove(b"Version");
    if !doc.trailer.has(b"ID") {
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        let a = h.finish();
        a.hash(&mut h);
        let id = [a.to_be_bytes(), h.finish().to_be_bytes()].concat();
        let id = Object::String(id, StringFormat::Hexadecimal);
        doc.trailer.set("ID", vec![id.clone(), id]);
    }
    doc.version = "1.7".into();
    doc.binary_mark = vec![0xE2, 0xE3, 0xCF, 0xD3];
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok((out, removed.into_iter().collect()))
}

/// True when the catalog metadata claims PDF/A conformance.
pub fn claims_pdfa(bytes: &[u8]) -> bool {
    let xmp = || -> Option<Vec<u8>> {
        let doc = Document::load_mem(bytes).ok()?;
        let m = doc.catalog().ok()?.get(b"Metadata").ok()?;
        doc.dereference(m)
            .ok()?
            .1
            .as_stream()
            .ok()?
            .get_plain_content_with_limit(MAX_CONTENT)
            .ok()
    };
    xmp().is_some_and(|x| x.windows(11).any(|w| w == b"pdfaid:part"))
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn iso_date(raw: &str) -> Option<String> {
    let s = raw.strip_prefix("D:").unwrap_or(raw);
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if !(4..=14).contains(&n) || !n.is_multiple_of(2) {
        return None;
    }
    let (d, rest) = s.split_at(n);
    let mut out = d[..4].to_string();
    for (at, sep) in [(4, "-"), (6, "-"), (8, "T"), (10, ":"), (12, ":")] {
        if n > at {
            out += sep;
            out += &d[at..at + 2];
        } else if at == 10 && n == 10 {
            out += ":00";
        }
    }
    let rest = rest.replace('\'', "");
    let tz = match rest.as_bytes() {
        [] => String::new(),
        [b'Z', ..] => "Z".into(),
        [s @ (b'+' | b'-'), h1, h2, m @ ..] if h1.is_ascii_digit() && h2.is_ascii_digit() => {
            let m = match m {
                [] => "00".to_string(),
                [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
                    format!("{}{}", *a as char, *b as char)
                }
                _ => return None,
            };
            format!("{}{}{}:{m}", *s as char, *h1 as char, *h2 as char)
        }
        _ => return None,
    };
    Some(if n > 8 { out + &tz } else { out })
}

fn xmp(doc: &mut Document, unicode: bool) -> String {
    let mut body = String::new();
    let info = info_id(doc).and_then(|id| doc.get_dictionary_mut(id).ok());
    if let Some(info) = info {
        info.remove(b"Trapped");
        for key in [
            "Title",
            "Author",
            "Subject",
            "Keywords",
            "Creator",
            "Producer",
            "CreationDate",
            "ModDate",
        ] {
            let Some(text) = info
                .get(key.as_bytes())
                .ok()
                .and_then(|v| v.as_str().ok())
                .map(decode)
            else {
                info.remove(key.as_bytes());
                continue;
            };
            let clean: String = text
                .chars()
                .filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
                .collect();
            let value = if key.ends_with("Date") {
                iso_date(&clean)
            } else {
                Some(clean.clone())
            };
            let Some(v) = value.filter(|v| !v.is_empty()).map(|v| escape(&v)) else {
                info.remove(key.as_bytes());
                continue;
            };
            if clean != text {
                info.set(key, Object::string_literal(encode(&clean)));
            }
            body += &match key {
                "Title" => format!("<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{v}</rdf:li></rdf:Alt></dc:title>"),
                "Author" => format!("<dc:creator><rdf:Seq><rdf:li>{v}</rdf:li></rdf:Seq></dc:creator>"),
                "Subject" => format!(
                    "<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{v}</rdf:li></rdf:Alt></dc:description>"
                ),
                "Keywords" => format!("<pdf:Keywords>{v}</pdf:Keywords>"),
                "Creator" => format!("<xmp:CreatorTool>{v}</xmp:CreatorTool>"),
                "Producer" => format!("<pdf:Producer>{v}</pdf:Producer>"),
                "CreationDate" => format!("<xmp:CreateDate>{v}</xmp:CreateDate>"),
                _ => format!("<xmp:ModifyDate>{v}</xmp:ModifyDate>"),
            };
            body += "\n";
        }
    }
    let conformance = if unicode { "U" } else { "B" };
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
<rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n\
<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>{conformance}</pdfaid:conformance>\n{body}\
</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    )
}

/// An ICC v2 sRGB display profile built from the IEC 61966-2-1 primaries and transfer curve.
pub fn srgb_icc() -> Vec<u8> {
    fn tag(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut t = sig.to_vec();
        t.extend([0; 4]);
        t.extend(body);
        while !t.len().is_multiple_of(4) {
            t.push(0);
        }
        t
    }
    let fixed = |v: f64| ((v * 65536.0).round() as i32).to_be_bytes();
    let xyz = |x, y, z| tag(b"XYZ ", &[fixed(x), fixed(y), fixed(z)].concat());
    let text = |s: &str| [s.as_bytes(), &[0]].concat();
    let mut desc = (text("sRGB IEC61966-2.1").len() as u32)
        .to_be_bytes()
        .to_vec();
    desc.extend(text("sRGB IEC61966-2.1"));
    desc.extend([0; 8 + 2 + 1 + 67]);
    let mut curve = 1024u32.to_be_bytes().to_vec();
    for i in 0..1024 {
        let x = i as f64 / 1023.0;
        let y = if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        };
        curve.extend(((y * 65535.0).round() as u16).to_be_bytes());
    }
    let tags: [(&[u8; 4], Vec<u8>); 7] = [
        (b"desc", tag(b"desc", &desc)),
        (b"cprt", tag(b"text", &text("No copyright, use freely"))),
        (b"wtpt", xyz(0.9642, 1.0, 0.8249)),
        (b"rXYZ", xyz(0.4360747, 0.2225045, 0.0139322)),
        (b"gXYZ", xyz(0.3850649, 0.7168786, 0.0971045)),
        (b"bXYZ", xyz(0.1430804, 0.0606169, 0.7141733)),
        (b"rTRC", tag(b"curv", &curve)),
    ];
    let mut table = 9u32.to_be_bytes().to_vec();
    let mut data: Vec<u8> = Vec::new();
    let start = 128 + 4 + 9 * 12;
    let mut entry = |sig: &[u8], at: usize, len: usize| {
        table.extend(sig);
        table.extend((at as u32).to_be_bytes());
        table.extend((len as u32).to_be_bytes());
    };
    for (sig, body) in &tags {
        let at = start + data.len();
        entry(*sig, at, body.len());
        if *sig == b"rTRC" {
            entry(b"gTRC", at, body.len());
            entry(b"bTRC", at, body.len());
        }
        data.extend(body);
    }
    let size = start + data.len();
    let mut out = Vec::with_capacity(size);
    out.extend((size as u32).to_be_bytes());
    out.extend([0; 4]);
    out.extend(0x0210_0000u32.to_be_bytes());
    out.extend(b"mntrRGB XYZ ");
    for v in [2026u16, 1, 1, 0, 0, 0] {
        out.extend(v.to_be_bytes());
    }
    out.extend(b"acsp");
    out.extend([0; 28]);
    out.extend([fixed(0.9642), fixed(1.0), fixed(0.8249)].concat());
    out.resize(128, 0);
    out.extend(table);
    out.extend(data);
    out
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    use std::path::Path;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures")
                .join(name),
        )
        .unwrap()
    }

    fn codes(found: &[PdfaBlocker]) -> Vec<&str> {
        found.iter().map(|b| b.code.as_str()).collect()
    }

    fn xmp_of(bytes: &[u8]) -> String {
        let doc = Document::load_mem(bytes).unwrap();
        let m = doc.catalog().unwrap().get(b"Metadata").unwrap();
        let s = doc.dereference(m).unwrap().1.as_stream().unwrap();
        assert!(!s.dict.has(b"Filter"));
        String::from_utf8(s.content.clone()).unwrap()
    }

    fn encrypted(user: &str) -> Vec<u8> {
        let mut doc = Document::load_mem(&fixture("javascript-launch.pdf")).unwrap();
        let id = Object::String(vec![7; 16], StringFormat::Hexadecimal);
        doc.trailer.set("ID", vec![id.clone(), id]);
        let version = EncryptionVersion::V2 {
            document: &doc,
            owner_password: "owner",
            user_password: user,
            key_length: 128,
            permissions: Permissions::default(),
        };
        let state = EncryptionState::try_from(version).unwrap();
        doc.encrypt(&state).unwrap();
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    /// REQ-PDA-10: unembedded fonts are listed with their page.
    #[test]
    fn check_lists_unembedded_font_with_page() {
        let found = check(&fixture("pdfa-candidate-unembedded.pdf"), false).unwrap();
        let font = found
            .iter()
            .find(|b| b.code == "font_not_embedded")
            .unwrap();
        assert_eq!(
            (font.page, font.detail.as_str(), font.removable),
            (Some(0), "Helvetica", false)
        );
        assert!(found.iter().any(|b| b.code == "javascript" && b.removable));
    }

    /// REQ-PDA-40: a blocker that cannot be removed stops conversion and is listed.
    #[test]
    fn convert_refuses_unembedded_font() {
        match convert(&fixture("pdfa-candidate-unembedded.pdf"), false) {
            Err(DomainError::PdfaBlocked(list)) => assert_eq!(list, "font_not_embedded"),
            other => panic!("expected refusal, got {:?}", other.map(|r| r.1)),
        }
    }

    /// REQ-PDA-20, REQ-PDA-60: the result is a new PDF/A-2b file; the source bytes are unchanged.
    #[test]
    fn converts_embedded_candidate() {
        let source = fixture("pdfa-candidate-embedded.pdf");
        let before = source.clone();
        assert!(check(&source, false).unwrap().iter().all(|b| b.removable));
        let (out, removed) = convert(&source, false).unwrap();
        assert_eq!(source, before);
        assert!(out.starts_with(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n"));
        assert_eq!(removed, ["annotation_flags", "interpolate"]);
        assert!(check(&out, false).unwrap().is_empty());
        assert!(claims_pdfa(&out) && !claims_pdfa(&source));
        let xmp = xmp_of(&out);
        assert!(xmp.contains("<pdfaid:part>2</pdfaid:part>"));
        assert!(xmp.contains("<pdfaid:conformance>B</pdfaid:conformance>"));
        assert!(xmp.contains("<rdf:li xml:lang=\"x-default\">Embedded candidate</rdf:li>"));
        assert!(xmp.contains("<xmp:CreateDate>2024-01-02T03:04:05+01:00</xmp:CreateDate>"));
        assert!(xmp.contains("<xmp:ModifyDate>2024-01-02</xmp:ModifyDate>"));
        let doc = Document::load_mem(&out).unwrap();
        assert_eq!(doc.trailer.get(b"ID").unwrap().as_array().unwrap().len(), 2);
        let intents = doc
            .catalog()
            .unwrap()
            .get(b"OutputIntents")
            .unwrap()
            .as_array()
            .unwrap();
        let intent = doc.dereference(&intents[0]).unwrap().1.as_dict().unwrap();
        assert_eq!(name(intent, b"S"), Some(&b"GTS_PDFA1"[..]));
        let profile = doc
            .dereference(intent.get(b"DestOutputProfile").unwrap())
            .unwrap()
            .1;
        assert_eq!(
            profile.as_stream().unwrap().decompressed_content().unwrap(),
            srgb_icc()
        );
    }

    /// REQ-PDA-50: hidden annotations are removed, not made visible.
    #[test]
    fn conversion_removes_hidden_annotations() {
        let mut doc = Document::load_mem(&fixture("pdfa-candidate-embedded.pdf")).unwrap();
        let page = doc.get_pages()[&1];
        let mut annots = match doc.get_dictionary(page).unwrap().get(b"Annots") {
            Ok(Object::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        for flags in [2, 32] {
            annots.push(
                doc.add_object(dictionary! {
                    "Type" => "Annot", "Subtype" => "Text", "F" => flags,
                    "Contents" => Object::string_literal("hidden-note"),
                    "Rect" => vec![10.into(), 10.into(), 10.into(), 10.into()],
                })
                .into(),
            );
        }
        doc.get_dictionary_mut(page).unwrap().set("Annots", annots);
        let mut source = Vec::new();
        doc.save_to(&mut source).unwrap();
        let (out, removed) = convert(&source, false).unwrap();
        assert!(removed.iter().any(|r| r == "annotation_flags"));
        let mut plain = Document::load_mem(&out).unwrap();
        plain.decompress();
        let mut raw = Vec::new();
        plain.save_to(&mut raw).unwrap();
        assert!(source.windows(11).any(|w| w == b"hidden-note"));
        assert!(!raw.windows(11).any(|w| w == b"hidden-note"));
        assert!(check(&out, false).unwrap().is_empty());
    }

    /// REQ-PDA-30: PDF/A-2u lists fonts without a Unicode mapping and converts once each has one.
    #[test]
    fn converts_to_pdfa_2u_when_every_font_has_unicode_mapping() {
        let source = fixture("pdfa-candidate-embedded.pdf");
        let gaps = check(&source, true).unwrap();
        assert!(gaps
            .iter()
            .any(|b| b.code == "unicode_mapping" && !b.removable));
        assert!(convert(&source, true).is_err());
        let mut doc = Document::load_mem(&source).unwrap();
        let fonts: Vec<ObjectId> = doc
            .objects
            .iter()
            .filter(|(_, o)| o.as_dict().is_ok_and(|d| name(d, b"Type") == Some(b"Font")))
            .map(|(id, _)| *id)
            .collect();
        let cmap = doc.add_object(Stream::new(
            dictionary! {},
            b"/CIDInit /ProcSet findresource begin end".to_vec(),
        ));
        for id in fonts {
            doc.get_dictionary_mut(id).unwrap().set("ToUnicode", cmap);
        }
        let mut with_cmap = Vec::new();
        doc.save_to(&mut with_cmap).unwrap();
        assert!(check(&with_cmap, true).unwrap().iter().all(|b| b.removable));
        let (out, _) = convert(&with_cmap, true).unwrap();
        assert!(check(&out, true).unwrap().is_empty());
        assert!(xmp_of(&out).contains("<pdfaid:conformance>U</pdfaid:conformance>"));
        assert!(xmp_of(&convert(&with_cmap, false).unwrap().0)
            .contains("<pdfaid:conformance>B</pdfaid:conformance>"));
    }

    /// REQ-PDA-50: JavaScript and launch actions are removed and reported.
    #[test]
    fn removes_javascript_and_launch() {
        let (out, removed) = convert(&fixture("javascript-launch.pdf"), false).unwrap();
        assert!(removed.contains(&"javascript".to_string()));
        assert!(removed.contains(&"launch".to_string()));
        let has = |needle: &[u8]| out.windows(needle.len()).any(|w| w == needle);
        assert!(!has(b"JavaScript") && !has(b"Launch") && !has(b"calc.exe") && !has(b"app.alert"));
        assert!(has(b"http://example.invalid/"));
        assert!(check(&out, false).unwrap().is_empty());
    }

    /// REQ-PDA-50: encryption with an empty user password is removed; a real password blocks.
    #[test]
    fn handles_encryption() {
        let open = encrypted("");
        assert!(codes(&check(&open, false).unwrap()).contains(&"encryption"));
        let (out, removed) = convert(&open, false).unwrap();
        assert!(removed.contains(&"encryption".to_string()));
        assert!(!Document::load_mem(&out).unwrap().trailer.has(b"Encrypt"));
        assert!(check(&out, false).unwrap().is_empty());
        let locked = encrypted("secret");
        assert_eq!(codes(&check(&locked, false).unwrap()), ["password"]);
        assert!(matches!(
            convert(&locked, false),
            Err(DomainError::PdfaBlocked(_))
        ));
    }

    #[test]
    fn converts_pdf_dates() {
        assert_eq!(
            iso_date("D:20240102030405Z").unwrap(),
            "2024-01-02T03:04:05Z"
        );
        assert_eq!(
            iso_date("D:202401020304-05'30'").unwrap(),
            "2024-01-02T03:04-05:30"
        );
        assert_eq!(iso_date("D:2024").unwrap(), "2024");
        assert_eq!(iso_date("D:2024010203").unwrap(), "2024-01-02T03:00");
        assert!(iso_date("yesterday").is_none());
        assert!(iso_date("D:20240102030405 junk").is_none());
    }

    #[test]
    fn icc_profile_is_well_formed() {
        let icc = srgb_icc();
        assert_eq!(
            u32::from_be_bytes(icc[..4].try_into().unwrap()) as usize,
            icc.len()
        );
        assert_eq!(&icc[12..20], b"mntrRGB ");
        assert_eq!(&icc[36..40], b"acsp");
        assert_eq!(u32::from_be_bytes(icc[128..132].try_into().unwrap()), 9);
    }

    /// REQ-PDA-20, REQ-PDA-30: writes the PDF/A-2b and PDF/A-2u conversions for scripts/verapdf-check.sh.
    /// REQ-FRM-190: field appearances are built before `/NeedAppearances` is removed.
    #[test]
    fn conversion_builds_field_appearances_for_need_appearances() {
        let mut doc = Document::load_mem(&fixture("acroform-needappearances.pdf")).unwrap();
        let found = fix(&mut doc, false);
        assert!(!codes(&found).contains(&"need_appearances"));
        let built = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .any(|s| {
                s.decompressed_content()
                    .is_ok_and(|c| String::from_utf8_lossy(&c).contains("(Prefilled) Tj"))
            });
        assert!(built);
    }

    #[test]
    #[ignore]
    #[allow(clippy::disallowed_methods)]
    fn exports_fixture_conversions_for_verapdf() {
        let Some(dir) = std::env::var_os("PDFA_EXPORT_DIR") else {
            return;
        };
        let dir = Path::new(&dir);
        for name in [
            "pdfa-candidate-embedded.pdf",
            "pdfa-candidate-unembedded.pdf",
            "paper-a.pdf",
            "multipage.pdf",
            "outline.pdf",
        ] {
            let source = fixture(name);
            let stem = name.trim_end_matches(".pdf");
            for (unicode, flavour) in [(false, "2b"), (true, "2u")] {
                match convert(&source, unicode) {
                    Ok((out, _)) => {
                        std::fs::write(dir.join(format!("{stem}-{flavour}.pdf")), out).unwrap()
                    }
                    Err(e) => eprintln!("skipped {stem} {flavour}: {e}"),
                }
            }
        }
    }
}
