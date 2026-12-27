use crate::util::{bad, decode, encode, info_id, utc_parts, MAX_CONTENT};
use annowltate_domain::Result;
use lopdf::{Document, Object, ObjectId, Stream};

#[derive(Clone, Copy)]
enum XmpShape {
    Alt,
    Seq,
    Text,
}

const XMP_WRITE: [(&str, XmpShape); 4] = [
    ("dc:title", XmpShape::Alt),
    ("dc:creator", XmpShape::Seq),
    ("dc:description", XmpShape::Alt),
    ("pdf:Keywords", XmpShape::Text),
];

const XMP_NAMESPACES: [(&str, &str); 3] = [
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("pdf", "http://ns.adobe.com/pdf/1.3/"),
    ("xmp", "http://ns.adobe.com/xap/1.0/"),
];

pub(crate) fn xmp_stream_id(doc: &Document) -> Option<ObjectId> {
    doc.catalog()
        .ok()?
        .get(b"Metadata")
        .ok()?
        .as_reference()
        .ok()
}

fn catalog_xmp(doc: &Document) -> Option<&Stream> {
    let (_, obj) = doc
        .dereference(doc.catalog().ok()?.get(b"Metadata").ok()?)
        .ok()?;
    obj.as_stream().ok()
}

pub(crate) fn xmp_text(doc: &Document) -> String {
    catalog_xmp(doc)
        .and_then(|s| s.get_plain_content_with_limit(MAX_CONTENT).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// True when the catalog metadata claims PDF/A conformance.
pub fn claims_pdfa(bytes: &[u8]) -> bool {
    let Ok(doc) = Document::load_mem(bytes) else {
        return false;
    };
    catalog_xmp(&doc)
        .and_then(|s| s.get_plain_content_with_limit(MAX_CONTENT).ok())
        .is_some_and(|x| x.windows(11).any(|w| w == b"pdfaid:part"))
}

pub(crate) fn xmp_date(unix_secs: u64) -> String {
    let (year, month, day, h, m, s) = utc_parts(unix_secs);
    format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z")
}

pub(crate) fn iso_date(raw: &str) -> Option<String> {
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

pub(crate) fn xmp_element(xmp: &str, name: &str) -> String {
    let needle = format!("<{name}");
    let mut search_from = 0;
    let start = loop {
        let Some(rel) = xmp[search_from..].find(&needle) else {
            return String::new();
        };
        let pos = search_from + rel;
        let after = pos + needle.len();
        if xmp
            .as_bytes()
            .get(after)
            .is_some_and(|b| matches!(b, b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n'))
        {
            break pos;
        }
        search_from = after;
    };
    let Some(open_end) = xmp[start..].find('>').map(|i| start + i + 1) else {
        return String::new();
    };
    if xmp.as_bytes().get(open_end.saturating_sub(2)) == Some(&b'/') {
        return String::new();
    }
    let Some(len) = xmp[open_end..].find(&format!("</{name}>")) else {
        return String::new();
    };
    let mut text = String::new();
    let mut in_tag = false;
    for c in xmp[open_end..open_end + len].chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

pub(crate) fn xmp_value(xmp: &str, tag: &str) -> Option<String> {
    let prefix = format!("pdfaid:{tag}");
    let at = xmp.find(&prefix)? + prefix.len();
    let rest = &xmp[at..];
    let rest = rest
        .strip_prefix('>')
        .or_else(|| rest.strip_prefix("=\""))?;
    Some(
        rest.chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect(),
    )
}

fn xmp_fragment(name: &str, shape: XmpShape, value: &str) -> String {
    let v = quick_xml::escape::escape(value);
    match shape {
        XmpShape::Alt => format!(
            "<{name}><rdf:Alt><rdf:li xml:lang=\"x-default\">{v}</rdf:li></rdf:Alt></{name}>"
        ),
        XmpShape::Seq => format!("<{name}><rdf:Seq><rdf:li>{v}</rdf:li></rdf:Seq></{name}>"),
        XmpShape::Text => format!("<{name}>{v}</{name}>"),
    }
}

/// REQ-MET-50
/// Replaces the four fields with `values` (an empty value removes the element) and sets ModifyDate.
/// Elements missing from the packet are added to the first rdf:Description.
pub(crate) fn sync_xmp(packet: &str, values: &[String; 4], modified: &str) -> Result<String> {
    use quick_xml::events::{BytesEnd, BytesStart, Event};
    let mut targets: Vec<(&'static str, Option<String>)> = XMP_WRITE
        .iter()
        .zip(values)
        .map(|((name, shape), v)| {
            (
                *name,
                (!v.is_empty()).then(|| xmp_fragment(name, *shape, v)),
            )
        })
        .collect();
    targets.push((
        "xmp:ModifyDate",
        Some(xmp_fragment("xmp:ModifyDate", XmpShape::Text, modified)),
    ));
    let fragment = |name: &str| -> Option<&str> {
        targets
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, f)| f.as_deref())
    };
    let namespaced = |e: &BytesStart| {
        let mut start = e.to_owned();
        for (prefix, uri) in XMP_NAMESPACES {
            let key = format!("xmlns:{prefix}");
            if !e.attributes().flatten().any(|a| a.key.as_ref() == key) {
                start.push_attribute((key.as_str(), uri));
            }
        }
        start
    };
    let mut reader = quick_xml::Reader::from_str(packet);
    reader.config_mut().trim_text(false);
    let mut out = quick_xml::Writer::new(Vec::new());
    let mut open: Option<&'static str> = None;
    let mut seen: Vec<&'static str> = Vec::new();
    let mut done = false;
    loop {
        let event = reader.read_event().map_err(bad)?;
        if let Some(name) = open.take() {
            match &event {
                Event::End(e) if e.name().as_ref() == name => {
                    if let Some(f) = fragment(name) {
                        out.get_mut().extend_from_slice(f.as_bytes());
                    }
                }
                _ => open = Some(name),
            }
            continue;
        }
        match &event {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => {
                if let Some(&(name, _)) = targets.iter().find(|(n, _)| *n == e.name().as_ref()) {
                    seen.push(name);
                    if matches!(event, Event::Start(_)) {
                        open = Some(name);
                    } else if let Some(f) = fragment(name) {
                        out.get_mut().extend_from_slice(f.as_bytes());
                    }
                } else if !done && e.name().as_ref() == "rdf:Description" {
                    out.write_event(Event::Start(namespaced(e))).map_err(bad)?;
                    if matches!(event, Event::Empty(_)) {
                        write_missing(&mut out, &targets, &seen);
                        out.write_event(Event::End(BytesEnd::new("rdf:Description")))
                            .map_err(bad)?;
                        done = true;
                    }
                } else {
                    out.write_event(event).map_err(bad)?;
                }
            }
            Event::End(e) if !done && e.name().as_ref() == "rdf:Description" => {
                write_missing(&mut out, &targets, &seen);
                out.write_event(event).map_err(bad)?;
                done = true;
            }
            _ => out.write_event(event).map_err(bad)?,
        }
    }
    String::from_utf8(out.into_inner()).map_err(bad)
}

fn write_missing(
    out: &mut quick_xml::Writer<Vec<u8>>,
    targets: &[(&'static str, Option<String>)],
    seen: &[&'static str],
) {
    for (name, fragment) in targets {
        if let Some(f) = fragment.as_deref().filter(|_| !seen.contains(name)) {
            out.get_mut().extend_from_slice(f.as_bytes());
        }
    }
}

const PDFA_INFO_MAP: [(&str, &str, XmpShape); 8] = [
    ("Title", "dc:title", XmpShape::Alt),
    ("Author", "dc:creator", XmpShape::Seq),
    ("Subject", "dc:description", XmpShape::Alt),
    ("Keywords", "pdf:Keywords", XmpShape::Text),
    ("Creator", "xmp:CreatorTool", XmpShape::Text),
    ("Producer", "pdf:Producer", XmpShape::Text),
    ("CreationDate", "xmp:CreateDate", XmpShape::Text),
    ("ModDate", "xmp:ModifyDate", XmpShape::Text),
];

pub(crate) fn build_pdfa_xmp(doc: &mut Document, unicode: bool) -> String {
    let mut body = String::new();
    let info = info_id(doc).and_then(|id| doc.get_dictionary_mut(id).ok());
    if let Some(info) = info {
        info.remove(b"Trapped");
        for (key, elem, shape) in PDFA_INFO_MAP {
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
            let Some(v) = value.filter(|v| !v.is_empty()) else {
                info.remove(key.as_bytes());
                continue;
            };
            if clean != text {
                info.set(key, Object::string_literal(encode(&clean)));
            }
            body.push_str(&xmp_fragment(elem, shape, &v));
            body.push('\n');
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

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    #[test]
    fn xmp_element_strips_containers_and_unescapes() {
        let xmp = "<dc:creator><rdf:Seq><rdf:li>A &amp; B</rdf:li></rdf:Seq></dc:creator>";
        assert_eq!(xmp_element(xmp, "dc:creator"), "A & B");
        assert_eq!(xmp_element(xmp, "dc:title"), "");
        assert_eq!(xmp_element("<pdf:Keywords/>", "pdf:Keywords"), "");
    }

    #[test]
    fn xmp_element_ignores_prefix_tag_names() {
        let xmp = "<dc:titleExtra>Wrong</dc:titleExtra><dc:title>Right</dc:title>";
        assert_eq!(xmp_element(xmp, "dc:title"), "Right");
        assert_eq!(
            xmp_element("<dc:titleExtra>Wrong</dc:titleExtra>", "dc:title"),
            ""
        );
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

    /// REQ-PDA-20: PDF dates become ISO 8601 only when the zone and length are valid.
    #[test]
    fn iso_date_keeps_zone_only_after_seconds_and_validates_it() {
        assert_eq!(iso_date("D:20240102").as_deref(), Some("2024-01-02"));
        assert_eq!(iso_date("D:20240102Z").as_deref(), Some("2024-01-02"));
        assert_eq!(
            iso_date("D:20240102030405+05").as_deref(),
            Some("2024-01-02T03:04:05+05:00")
        );
        assert_eq!(
            iso_date("D:20240102030405+05'30'").as_deref(),
            Some("2024-01-02T03:04:05+05:30")
        );
        assert!(iso_date("D:20240102030405+0X").is_none());
        assert!(iso_date("D:20240102030405+X5").is_none());
        assert!(iso_date("D:20240102030405+05a5").is_none());
        assert!(iso_date("D:20240102030405+05ab").is_none());
    }

    /// REQ-PDA-20: each Info field becomes its XMP element; `Trapped` is dropped.
    #[test]
    fn xmp_writes_each_info_field_to_its_element() {
        let mut doc = Document::with_version("1.7");
        let info = doc.add_object(dictionary! {
            "Title" => Object::string_literal("Doc"),
            "Author" => Object::string_literal("Jane"),
            "Subject" => Object::string_literal("Subj"),
            "Keywords" => Object::string_literal("k1"),
            "Creator" => Object::string_literal("App"),
            "Producer" => Object::string_literal("Prod"),
            "CreationDate" => Object::string_literal("D:20240102030405Z"),
            "ModDate" => Object::string_literal("D:20240103"),
            "Trapped" => "True",
        });
        doc.trailer.set("Info", info);
        let body = build_pdfa_xmp(&mut doc, false);
        for line in [
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Doc</rdf:li></rdf:Alt></dc:title>",
            "<dc:creator><rdf:Seq><rdf:li>Jane</rdf:li></rdf:Seq></dc:creator>",
            "<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">Subj</rdf:li></rdf:Alt></dc:description>",
            "<pdf:Keywords>k1</pdf:Keywords>",
            "<xmp:CreatorTool>App</xmp:CreatorTool>",
            "<pdf:Producer>Prod</pdf:Producer>",
            "<xmp:CreateDate>2024-01-02T03:04:05Z</xmp:CreateDate>",
            "<xmp:ModifyDate>2024-01-03</xmp:ModifyDate>",
        ] {
            assert!(body.contains(line), "missing {line}");
        }
        assert!(!doc.get_dictionary(info).unwrap().has(b"Trapped"));
    }

    /// REQ-PDA-20: control characters are removed from the XMP value and from the Info entry.
    #[test]
    fn xmp_stores_control_free_info_values_back_in_info() {
        let mut doc = Document::with_version("1.7");
        let info = doc.add_object(dictionary! {
            "Title" => Object::string_literal(encode("A\u{1}B")),
        });
        doc.trailer.set("Info", info);
        let body = build_pdfa_xmp(&mut doc, false);
        assert!(body.contains("<rdf:li xml:lang=\"x-default\">AB</rdf:li>"));
        let title = doc
            .get_dictionary(info)
            .unwrap()
            .get(b"Title")
            .unwrap()
            .as_str()
            .unwrap();
        assert_eq!(decode(title), "AB");
    }

    /// REQ-PDA-40: the PDF/A claim is read from the catalog metadata only when it names pdfaid:part.
    #[test]
    fn claims_pdfa_checks_pdfaid_in_catalog_metadata() {
        let mut doc = Document::load_mem(include_bytes!(
            "../../../fixtures/pdfa-candidate-embedded.pdf"
        ))
        .unwrap();
        let mut save_with_xmp = |xmp: &[u8]| -> Vec<u8> {
            let id = doc.add_object(
                Stream::new(
                    dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
                    xmp.to_vec(),
                )
                .with_compression(false),
            );
            doc.catalog_mut().unwrap().set("Metadata", id);
            let mut out = Vec::new();
            doc.save_to(&mut out).unwrap();
            out
        };
        assert!(!claims_pdfa(&save_with_xmp(
            b"<x:xmpmeta>plain</x:xmpmeta>"
        )));
        assert!(claims_pdfa(&save_with_xmp(b"<pdfaid:part>2</pdfaid:part>")));
    }
}
