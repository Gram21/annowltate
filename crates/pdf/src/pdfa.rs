use crate::forms;
use crate::gc::purge;
use crate::icc::srgb_icc;
use crate::util::{bad, deref_dict, page_resources_chain, save_doc, MAX_CONTENT};
use crate::xmp::build_pdfa_xmp;
use annowltate_domain::{DomainError, PdfaBlocker, Result};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Ord, PartialOrd, Eq, PartialEq)]
struct Finding {
    page: Option<u32>,
    code: &'static str,
    detail: String,
    removable: bool,
}

type Found = BTreeSet<Finding>;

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

const ANNOT_FLAG_INVISIBLE: i64 = 1 << 0;
const ANNOT_FLAG_HIDDEN: i64 = 1 << 1;
const ANNOT_FLAG_PRINT: i64 = 1 << 2;
const ANNOT_FLAG_NO_VIEW: i64 = 1 << 5;
const ANNOT_FLAG_TOGGLE_NO_VIEW: i64 = 1 << 8;
const ANNOT_FLAGS_FORBIDDEN: i64 =
    ANNOT_FLAG_INVISIBLE | ANNOT_FLAG_HIDDEN | ANNOT_FLAG_NO_VIEW | ANNOT_FLAG_TOGGLE_NO_VIEW;
const ANNOT_FLAGS_HIDDEN: i64 = ANNOT_FLAG_HIDDEN | ANNOT_FLAG_NO_VIEW;
const MAX_WALK_DEPTH: usize = 128;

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
    walk_depth(obj, f, MAX_WALK_DEPTH);
}

fn walk_depth<'a, F: FnMut(&'a Dictionary)>(obj: &'a Object, f: &mut F, depth: usize) {
    if depth == 0 {
        return;
    }
    let d = match obj {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &s.dict,
        Object::Array(a) => return a.iter().for_each(|v| walk_depth(v, f, depth - 1)),
        _ => return,
    };
    f(d);
    d.iter().for_each(|(_, v)| walk_depth(v, f, depth - 1));
}

fn walk_mut<F: FnMut(&mut Dictionary)>(obj: &mut Object, f: &mut F) {
    walk_mut_depth(obj, f, MAX_WALK_DEPTH);
}

fn walk_mut_depth<F: FnMut(&mut Dictionary)>(obj: &mut Object, f: &mut F, depth: usize) {
    if depth == 0 {
        return;
    }
    let d = match obj {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &mut s.dict,
        Object::Array(a) => return a.iter_mut().for_each(|v| walk_mut_depth(v, f, depth - 1)),
        _ => return,
    };
    f(d);
    d.iter_mut()
        .for_each(|(_, v)| walk_mut_depth(v, f, depth - 1));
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

fn check_stream_cmyk(
    bytes: std::result::Result<Vec<u8>, lopdf::Error>,
    page: Option<u32>,
    found: &mut Found,
) {
    match bytes.and_then(|c| Content::decode(&c)) {
        Ok(c) if cmyk_ops(&c.operations) => {
            found.insert(Finding {
                page,
                code: "cmyk",
                detail: String::new(),
                removable: false,
            });
        }
        Ok(_) => {}
        Err(_) => {
            found.insert(Finding {
                page,
                code: "content",
                detail: String::new(),
                removable: false,
            });
        }
    }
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
        for fonts in page_resources_chain(doc, pid)
            .into_iter()
            .filter_map(|r| r.get(b"Font").ok())
        {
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
        found.insert(Finding {
            page,
            code,
            detail: String::from_utf8_lossy(detail).into_owned(),
            removable: false,
        });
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
        let wanted = (flags | ANNOT_FLAG_PRINT) & !ANNOT_FLAGS_FORBIDDEN;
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
            .is_ok_and(|f| f & ANNOT_FLAGS_HIDDEN != 0)
}

/// REQ-PDA-50
fn fix(doc: &mut Document, unicode: bool) -> Vec<PdfaBlocker> {
    let mut found = Found::new();
    if doc.is_encrypted() {
        found.insert(Finding {
            page: None,
            code: "password",
            detail: String::new(),
            removable: false,
        });
        return finish(found);
    }
    if doc.was_encrypted() {
        doc.encryption_state = None;
        found.insert(Finding {
            page: None,
            code: "encryption",
            detail: String::new(),
            removable: true,
        });
    }
    if forms::settle(doc).is_err() {
        found.insert(Finding {
            page: None,
            code: "need_appearances",
            detail: String::new(),
            removable: false,
        });
    }
    let pages = page_map(doc);
    let mut actions = HashMap::new();
    let mut appearances = HashSet::new();
    for (n, pid) in doc.get_pages() {
        check_stream_cmyk(
            doc.get_page_content_with_limit(pid, MAX_CONTENT),
            Some(n - 1),
            &mut found,
        );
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
            check_stream_cmyk(
                s.get_plain_content_with_limit(MAX_CONTENT),
                page,
                &mut found,
            );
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
        found.insert(Finding {
            page: pages.get(id).copied(),
            code: "annotation_flags",
            detail: String::new(),
            removable: true,
        });
    }
    purge(doc, hidden, &HashSet::new());
    for (id, obj) in doc.objects.iter_mut() {
        let page = pages.get(id).copied();
        let mut fix = |code: &'static str| {
            found.insert(Finding {
                page,
                code,
                detail: String::new(),
                removable: true,
            });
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
        .map(|f| PdfaBlocker {
            page: f.page,
            code: f.code.into(),
            detail: f.detail,
            removable: f.removable,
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
    let xmp = build_pdfa_xmp(&mut doc, unicode);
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
    Ok((save_doc(doc)?, removed.into_iter().collect()))
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use crate::xmp::claims_pdfa;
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
        for flags in [ANNOT_FLAG_HIDDEN, ANNOT_FLAG_NO_VIEW] {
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

    fn page_tree(doc: &mut Document, pages: Vec<Dictionary>) -> Vec<ObjectId> {
        let pages_id = doc.new_object_id();
        let ids: Vec<ObjectId> = pages
            .into_iter()
            .map(|mut p| {
                p.set("Type", "Page");
                p.set("Parent", pages_id);
                doc.add_object(p)
            })
            .collect();
        let kids: Vec<Object> = ids.iter().map(|id| (*id).into()).collect();
        doc.set_object(
            pages_id,
            dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => ids.len() as i64 },
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        ids
    }

    fn page_with(doc: &mut Document, contents: Stream) -> Dictionary {
        dictionary! { "Contents" => doc.add_object(contents) }
    }

    fn rect(c: [i64; 4]) -> Object {
        Object::Array(c.into_iter().map(Object::Integer).collect())
    }

    fn inspected(d: Dictionary) -> Vec<&'static str> {
        let mut found = Found::new();
        inspect(&Document::new(), &d, Some(0), &mut found, false);
        found.iter().map(|f| f.code).collect()
    }

    fn repaired(mut d: Dictionary) -> (Dictionary, Vec<&'static str>) {
        let mut fixes = Vec::new();
        repair(&mut d, &HashMap::new(), &mut |c| fixes.push(c));
        (d, fixes)
    }

    /// REQ-PDA-50: each forbidden action type is named; a named action is only allowed for page navigation.
    #[test]
    fn action_code_names_forbidden_actions_only() {
        let action = |s: &str| dictionary! { "S" => s };
        assert_eq!(action_code(&action("JavaScript")), Some("javascript"));
        assert_eq!(action_code(&action("Launch")), Some("launch"));
        assert_eq!(action_code(&action("Sound")), Some("action"));
        assert_eq!(action_code(&action("GoTo3DView")), Some("action"));
        assert_eq!(action_code(&action("GoTo")), None);
        assert_eq!(action_code(&action("Named")), Some("action"));
        assert_eq!(
            action_code(&dictionary! { "S" => "Named", "N" => "NextPage" }),
            None
        );
        assert_eq!(
            action_code(&dictionary! { "S" => "Named", "N" => "Custom" }),
            Some("action")
        );
    }

    /// REQ-PDA-50: a forbidden action is found inside an array or through a reference.
    #[test]
    fn bad_action_finds_forbidden_action_in_arrays_and_references() {
        let mut actions: HashMap<ObjectId, &'static str> = HashMap::new();
        actions.insert((7, 0), "launch");
        let nested = Object::Array(vec![
            Object::Integer(1),
            Object::Dictionary(dictionary! { "S" => "JavaScript" }),
        ]);
        assert_eq!(bad_action(&nested, &HashMap::new()), Some("javascript"));
        assert_eq!(
            bad_action(&Object::Reference((7, 0)), &actions),
            Some("launch")
        );
        assert_eq!(
            bad_action(&Object::Array(vec![Object::Integer(1)]), &actions),
            None
        );
    }

    #[test]
    fn walk_visits_dictionaries_inside_arrays_and_streams() {
        let root = Object::Array(vec![
            Object::Dictionary(dictionary! { "Tag" => "array" }),
            Object::Stream(Stream::new(dictionary! { "Tag" => "stream" }, Vec::new())),
            Object::Dictionary(dictionary! {
                "Kids" => vec![Object::Dictionary(dictionary! { "Tag" => "nested" })]
            }),
        ]);
        let mut tags = Vec::new();
        walk(&root, &mut |d| {
            tags.push(String::from_utf8_lossy(name(d, b"Tag").unwrap_or_default()).into_owned())
        });
        assert_eq!(tags, ["array", "stream", "", "nested"]);
    }

    #[test]
    fn walk_mut_reaches_dictionaries_inside_arrays_and_streams() {
        let mut root = Object::Array(vec![
            Object::Dictionary(dictionary! { "Tag" => "array" }),
            Object::Stream(Stream::new(dictionary! { "Tag" => "stream" }, Vec::new())),
        ]);
        walk_mut(&mut root, &mut |d| d.set("Seen", true));
        let Object::Array(items) = &root else {
            unreachable!()
        };
        assert!(items[0].as_dict().unwrap().has(b"Seen"));
        assert!(items[1].as_stream().unwrap().dict.has(b"Seen"));
    }

    #[test]
    fn is_cmyk_matches_device_cmyk_name_or_array_member() {
        assert!(is_cmyk(&Object::from("DeviceCMYK")));
        assert!(is_cmyk(&Object::Array(vec![
            Object::from("ICCBased"),
            Object::from("DeviceCMYK"),
        ])));
        assert!(!is_cmyk(&Object::from("DeviceRGB")));
        assert!(!is_cmyk(&Object::Array(vec![Object::from("DeviceGray")])));
        assert!(!is_cmyk(&Object::Integer(1)));
    }

    #[test]
    fn cmyk_ops_detects_cmyk_colour_operators() {
        let op = |o: &str, operands: Vec<Object>| Operation::new(o, operands);
        assert!(cmyk_ops(&[op("k", vec![0.into(); 4])]));
        assert!(cmyk_ops(&[op("K", vec![0.into(); 4])]));
        assert!(cmyk_ops(&[op("cs", vec![Object::from("DeviceCMYK")])]));
        assert!(cmyk_ops(&[op("CS", vec![Object::from("DeviceCMYK")])]));
        assert!(!cmyk_ops(&[op("cs", vec![Object::from("DeviceRGB")])]));
        assert!(!cmyk_ops(&[op("cs", vec![])]));
        assert!(!cmyk_ops(&[op("rg", vec![0.into(); 3])]));
    }

    #[test]
    fn page_map_attributes_annotations_to_their_page() {
        let mut doc = Document::with_version("1.7");
        let annot = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link" });
        let pages = page_tree(
            &mut doc,
            vec![
                dictionary! {},
                dictionary! { "Annots" => vec![annot.into()] },
            ],
        );
        let map = page_map(&doc);
        assert_eq!(map.get(&pages[0]), Some(&0));
        assert_eq!(map.get(&pages[1]), Some(&1));
        assert_eq!(map.get(&annot), Some(&1));
    }

    /// REQ-PDA-10: an annotation without a normal appearance is listed unless its rectangle is empty.
    #[test]
    fn inspect_flags_annotations_without_appearance_unless_rect_is_empty() {
        let widget = |c: [i64; 4]| dictionary! { "Subtype" => "Widget", "Rect" => rect(c) };
        assert_eq!(inspected(widget([0, 0, 10, 10])), ["annotation_appearance"]);
        assert_eq!(inspected(widget([0, 0, 10, 5])), ["annotation_appearance"]);
        assert_eq!(inspected(widget([10, 0, 10, 5])), ["annotation_appearance"]);
        assert!(inspected(widget([10, 10, 10, 10])).is_empty());
        assert!(inspected(dictionary! {
            "Subtype" => "Widget",
            "Rect" => rect([0, 0, 10, 10]),
            "AP" => dictionary! { "N" => 1 },
        })
        .is_empty());
        assert!(
            inspected(dictionary! { "Subtype" => "Popup", "Rect" => rect([0, 0, 10, 10]) })
                .is_empty()
        );
        assert!(
            inspected(dictionary! { "Subtype" => "Link", "Rect" => rect([0, 0, 10, 10]) })
                .is_empty()
        );
        assert!(inspected(dictionary! { "Rect" => rect([0, 0, 10, 10]) }).is_empty());
    }

    /// REQ-PDA-10: PostScript, transfer functions, LZW, embedded files, CMYK and optional content are listed.
    #[test]
    fn inspect_flags_forbidden_objects_by_key() {
        assert_eq!(inspected(dictionary! { "Subtype" => "PS" }), ["postscript"]);
        assert_eq!(
            inspected(dictionary! { "Subtype2" => "PS" }),
            ["postscript"]
        );
        assert_eq!(
            inspected(dictionary! { "TR" => "Identity" }),
            ["transfer_function"]
        );
        assert_eq!(
            inspected(dictionary! { "TR2" => "Identity" }),
            ["transfer_function"]
        );
        assert!(inspected(dictionary! { "TR2" => "Default" }).is_empty());
        assert_eq!(inspected(dictionary! { "Filter" => "LZWDecode" }), ["lzw"]);
        assert_eq!(
            inspected(
                dictionary! { "Filter" => vec![Object::from("FlateDecode"), Object::from("LZWDecode")] }
            ),
            ["lzw"]
        );
        assert!(inspected(dictionary! { "Filter" => "FlateDecode" }).is_empty());
        assert_eq!(inspected(dictionary! { "EF" => 1 }), ["embedded_file"]);
        assert_eq!(
            inspected(dictionary! { "EmbeddedFiles" => 1 }),
            ["embedded_file"]
        );
        assert_eq!(
            inspected(dictionary! { "OCProperties" => 1 }),
            ["optional_content"]
        );
        assert_eq!(
            inspected(dictionary! { "ColorSpace" => "DeviceCMYK" }),
            ["cmyk"]
        );
        assert!(inspected(dictionary! { "Alternate" => "DeviceCMYK" }).is_empty());
    }

    #[test]
    fn strip_states_removes_down_and_rollover_appearances() {
        let mut ap = dictionary! { "N" => 1, "D" => 2, "R" => 3 };
        assert!(strip_states(&mut ap));
        assert!(ap.has(b"N") && !ap.has(b"D") && !ap.has(b"R"));
        assert!(strip_states(&mut dictionary! { "D" => 2 }));
        assert!(strip_states(&mut dictionary! { "R" => 3 }));
        assert!(!strip_states(&mut dictionary! { "N" => 1 }));
    }

    /// REQ-PDA-50: annotation flags keep only print and clear the invisible, hidden, no-view and locked bits.
    #[test]
    fn repair_sets_annotation_flags_to_print_only() {
        let cases: [(Option<i64>, i64); 8] = [
            (None, 4),
            (Some(4), 4),
            (Some(1), 4),
            (Some(2), 4),
            (Some(32), 4),
            (Some(256), 4),
            (Some(291), 4),
            (Some(8), 12),
        ];
        for (before, after) in cases {
            let mut d = dictionary! { "Subtype" => "Widget", "Rect" => rect([0, 0, 10, 10]) };
            if let Some(f) = before {
                d.set("F", f);
            }
            let (d, fixes) = repaired(d);
            assert_eq!(d.get(b"F").unwrap().as_i64().unwrap(), after, "{before:?}");
            assert_eq!(fixes.contains(&"annotation_flags"), before != Some(after));
        }
    }

    /// REQ-PDA-50: `NeedAppearances` is removed and `Interpolate` is set to false, each reported.
    #[test]
    fn repair_clears_form_and_image_settings() {
        let (d, fixes) = repaired(dictionary! {
            "NeedAppearances" => true,
            "Interpolate" => true,
        });
        assert!(!d.has(b"NeedAppearances"));
        assert!(!d.get(b"Interpolate").unwrap().as_bool().unwrap());
        assert_eq!(fixes, ["need_appearances", "interpolate"]);
    }

    /// REQ-PDA-10: a page whose content cannot be read or holds CMYK is reported on that page.
    #[test]
    fn fix_reports_cmyk_and_unreadable_content_per_page() {
        let mut doc = Document::with_version("1.7");
        let clean = page_with(&mut doc, Stream::new(dictionary! {}, b"0 0 1 rg".to_vec()));
        let cmyk = page_with(&mut doc, Stream::new(dictionary! {}, b"0 0 0 1 k".to_vec()));
        let broken = page_with(&mut doc, Stream::new(dictionary! {}, b"BI".to_vec()));
        page_tree(&mut doc, vec![clean, cmyk, broken]);
        let found = fix(&mut doc, false);
        assert_eq!(
            found
                .iter()
                .map(|b| (b.page, b.code.as_str()))
                .collect::<Vec<_>>(),
            [(Some(1), "cmyk"), (Some(2), "content")]
        );
    }

    /// REQ-PDA-10: only form XObjects have their content checked for CMYK and decodability.
    #[test]
    fn fix_inspects_only_form_xobject_content() {
        let mut doc = Document::with_version("1.7");
        doc.add_object(Stream::new(
            dictionary! { "Subtype" => "Form" },
            b"0 0 1 rg".to_vec(),
        ));
        doc.add_object(Stream::new(
            dictionary! { "Subtype" => "Form" },
            b"0 0 0 1 k".to_vec(),
        ));
        doc.add_object(Stream::new(
            dictionary! { "Subtype" => "Image", "Filter" => "FlateDecode" },
            b"not zlib".to_vec(),
        ));
        page_tree(&mut doc, vec![dictionary! {}]);
        let found = fix(&mut doc, false);
        assert_eq!(codes(&found), ["cmyk"]);
        assert_eq!(found[0].page, None);
        let mut rgb_only = Document::with_version("1.7");
        rgb_only.add_object(Stream::new(
            dictionary! { "Subtype" => "Form" },
            b"0 0 1 rg".to_vec(),
        ));
        page_tree(&mut rgb_only, vec![dictionary! {}]);
        assert!(fix(&mut rgb_only, false).is_empty());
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
