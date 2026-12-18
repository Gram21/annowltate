use crate::meta::{decode, info_id};
use annowltate_domain::{DomainError, Result};
use lopdf::{Dictionary, Document, Object, ObjectId};

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

pub const ALL_FIELDS: [&str; 8] = [
    "Title",
    "Author",
    "Subject",
    "Keywords",
    "Creator",
    "Producer",
    "CreationDate",
    "ModDate",
];

/// REQ-MET-10
pub fn metadata_all(bytes: &[u8]) -> Result<[String; 8]> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let info = info_id(&doc).and_then(|id| doc.get_dictionary(id).ok());
    Ok(ALL_FIELDS.map(|f| {
        info.and_then(|d| d.get(f.as_bytes()).ok())
            .and_then(|o| o.as_str().ok())
            .map(decode)
            .unwrap_or_default()
    }))
}

fn pdf_date(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rest = unix_secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "D:{year:04}{month:02}{day:02}{:02}{:02}{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// Sets ModDate and keeps CreationDate; encrypted documents stay unchanged.
pub fn touch_mod_date(bytes: &[u8], unix_secs: u64) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Ok(bytes.to_vec());
    }
    let id = match info_id(&doc) {
        Some(id) => id,
        None => {
            let id = doc.add_object(Dictionary::new());
            doc.trailer.set("Info", id);
            id
        }
    };
    doc.get_dictionary_mut(id)
        .map_err(bad)?
        .set("ModDate", Object::string_literal(pdf_date(unix_secs)));
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub field: &'static str,
    pub info: String,
    pub xmp: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Properties {
    pub version: String,
    pub pages: usize,
    pub first_page_size: Option<[f64; 2]>,
    pub file_size: usize,
    pub encrypted: bool,
    pub tagged: bool,
    pub pdfa: String,
    pub conflicts: Vec<Conflict>,
}

const XMP_FIELDS: [(&str, &str, &str); 4] = [
    ("title", "Title", "dc:title"),
    ("author", "Author", "dc:creator"),
    ("subject", "Subject", "dc:description"),
    ("keywords", "Keywords", "pdf:Keywords"),
];

fn xmp_element(xmp: &str, name: &str) -> String {
    let Some(start) = xmp.find(&format!("<{name}")) else {
        return String::new();
    };
    let Some(open_end) = xmp[start..].find('>').map(|i| start + i + 1) else {
        return String::new();
    };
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

fn media_box(doc: &Document, mut id: ObjectId) -> Option<[f64; 2]> {
    for _ in 0..32 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(arr) = dict
            .get(b"MediaBox")
            .and_then(|o| doc.dereference(o))
            .map(|(_, o)| o)
            .and_then(Object::as_array)
        {
            let n: Vec<f64> = arr
                .iter()
                .filter_map(|o| o.as_float().ok().map(f64::from))
                .collect();
            return (n.len() == 4).then(|| [(n[2] - n[0]).abs(), (n[3] - n[1]).abs()]);
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn xmp_value(xmp: &str, tag: &str) -> Option<String> {
    let at = xmp.find(&format!("pdfaid:{tag}"))? + 7 + tag.len();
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

pub(crate) fn xmp_stream_id(doc: &Document) -> Option<ObjectId> {
    doc.catalog()
        .ok()?
        .get(b"Metadata")
        .ok()?
        .as_reference()
        .ok()
}

pub(crate) fn xmp_text(doc: &Document) -> String {
    catalog_xmp(doc)
        .and_then(|s| {
            s.get_plain_content_with_limit(crate::redact::MAX_CONTENT)
                .ok()
        })
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

fn catalog_xmp(doc: &Document) -> Option<&lopdf::Stream> {
    let (_, obj) = doc
        .dereference(doc.catalog().ok()?.get(b"Metadata").ok()?)
        .ok()?;
    obj.as_stream().ok()
}

pub fn xmp_packet(bytes: &[u8]) -> Result<String> {
    Ok(xmp_text(&Document::load_mem(bytes).map_err(bad)?))
}

pub(crate) fn xmp_date(unix_secs: u64) -> String {
    let d = pdf_date(unix_secs);
    format!(
        "{}-{}-{}T{}:{}:{}Z",
        &d[2..6],
        &d[6..8],
        &d[8..10],
        &d[10..12],
        &d[12..14],
        &d[14..16]
    )
}

#[derive(Clone, Copy)]
enum Shape {
    Alt,
    Seq,
    Text,
}

const XMP_WRITE: [(&str, Shape); 4] = [
    ("dc:title", Shape::Alt),
    ("dc:creator", Shape::Seq),
    ("dc:description", Shape::Alt),
    ("pdf:Keywords", Shape::Text),
];

const XMP_NAMESPACES: [(&str, &str); 3] = [
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("pdf", "http://ns.adobe.com/pdf/1.3/"),
    ("xmp", "http://ns.adobe.com/xap/1.0/"),
];

fn xmp_fragment(name: &str, shape: Shape, value: &str) -> String {
    let v = quick_xml::escape::escape(value);
    match shape {
        Shape::Alt => format!(
            "<{name}><rdf:Alt><rdf:li xml:lang=\"x-default\">{v}</rdf:li></rdf:Alt></{name}>"
        ),
        Shape::Seq => format!("<{name}><rdf:Seq><rdf:li>{v}</rdf:li></rdf:Seq></{name}>"),
        Shape::Text => format!("<{name}>{v}</{name}>"),
    }
}

/// REQ-MET-50
/// Replaces the four fields with `values` (an empty value removes the element) and sets ModifyDate.
/// Elements missing from the packet are added to the first rdf:Description.
pub(crate) fn sync_xmp(packet: &str, values: &[String; 4], modified: &str) -> Result<String> {
    use quick_xml::events::{BytesEnd, BytesStart, Event};
    let mut targets: Vec<(&str, Option<String>)> = XMP_WRITE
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
        Some(xmp_fragment("xmp:ModifyDate", Shape::Text, modified)),
    ));
    let fragment = |name: &str| {
        targets
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, f)| f.clone())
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
    let mut open: Option<String> = None;
    let mut seen: Vec<String> = Vec::new();
    let mut done = false;
    loop {
        let event = reader.read_event().map_err(bad)?;
        if let Some(name) = open.take() {
            match &event {
                Event::End(e) if e.name().as_ref() == name => {
                    if let Some(f) = fragment(&name) {
                        out.get_mut().extend_from_slice(f.as_bytes());
                    }
                }
                _ => open = Some(name),
            }
            continue;
        }
        match &event {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e)
                if targets.iter().any(|(n, _)| *n == e.name().as_ref()) =>
            {
                let name = e.name().as_ref().to_owned();
                seen.push(name.clone());
                if matches!(event, Event::Start(_)) {
                    open = Some(name);
                } else if let Some(f) = fragment(&name) {
                    out.get_mut().extend_from_slice(f.as_bytes());
                }
            }
            Event::Start(e) if !done && e.name().as_ref() == "rdf:Description" => {
                out.write_event(Event::Start(namespaced(e))).map_err(bad)?;
            }
            Event::Empty(e) if !done && e.name().as_ref() == "rdf:Description" => {
                out.write_event(Event::Start(namespaced(e))).map_err(bad)?;
                write_missing(&mut out, &targets, &seen);
                out.write_event(Event::End(BytesEnd::new("rdf:Description")))
                    .map_err(bad)?;
                done = true;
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
    targets: &[(&str, Option<String>)],
    seen: &[String],
) {
    for (name, fragment) in targets {
        if let Some(f) = fragment
            .as_ref()
            .filter(|_| !seen.iter().any(|s| s == name))
        {
            out.get_mut().extend_from_slice(f.as_bytes());
        }
    }
}

/// REQ-MET-20
pub fn properties(bytes: &[u8]) -> Result<Properties> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let pages = doc.get_pages();
    let catalog = doc.catalog().ok();
    let tagged = catalog
        .and_then(|c| c.get(b"MarkInfo").and_then(|o| doc.dereference(o)).ok())
        .and_then(|(_, o)| o.as_dict().ok())
        .and_then(|d| d.get(b"Marked").ok())
        .is_some_and(|o| matches!(o, Object::Boolean(true)));
    let xmp = xmp_text(&doc);
    let pdfa = match xmp_value(&xmp, "part") {
        Some(part) => format!(
            "{part}{}",
            xmp_value(&xmp, "conformance").unwrap_or_default()
        ),
        None => String::new(),
    };
    let info = info_id(&doc).and_then(|id| doc.get_dictionary(id).ok());
    let conflicts = XMP_FIELDS
        .iter()
        .filter_map(|&(field, key, element)| {
            let info_value = info
                .and_then(|d| d.get(key.as_bytes()).ok())
                .and_then(|o| o.as_str().ok())
                .map(decode)
                .unwrap_or_default();
            let xmp_value = xmp_element(&xmp, element);
            (!xmp_value.is_empty() && xmp_value != info_value).then_some(Conflict {
                field,
                info: info_value,
                xmp: xmp_value,
            })
        })
        .collect();
    Ok(Properties {
        version: doc.version.clone(),
        pages: pages.len(),
        first_page_size: pages.values().next().and_then(|id| media_box(&doc, *id)),
        file_size: bytes.len(),
        encrypted: doc.is_encrypted(),
        tagged,
        pdfa,
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        match name {
            "encrypted.pdf" => include_bytes!("../../../fixtures/encrypted.pdf").to_vec(),
            "metadata.pdf" => include_bytes!("../../../fixtures/metadata.pdf").to_vec(),
            _ => include_bytes!("../../../fixtures/multipage.pdf").to_vec(),
        }
    }

    #[test]
    fn pdf_date_formats_utc() {
        assert_eq!(pdf_date(0), "D:19700101000000Z");
        assert_eq!(pdf_date(1_709_210_096), "D:20240229123456Z");
    }

    /// REQ-MET-60
    #[test]
    fn touch_sets_mod_date_and_keeps_creation_date() {
        let base = crate::set_metadata(
            &fixture("multipage.pdf"),
            &["T".into(), String::new(), String::new(), String::new()],
        )
        .unwrap();
        let mut doc = Document::load_mem(&base).unwrap();
        let id = info_id(&doc).unwrap();
        doc.get_dictionary_mut(id)
            .unwrap()
            .set("CreationDate", Object::string_literal("D:20200101000000Z"));
        let mut with_creation = Vec::new();
        doc.save_to(&mut with_creation).unwrap();

        let out = touch_mod_date(&with_creation, 1_709_210_096).unwrap();
        let all = metadata_all(&out).unwrap();
        assert_eq!(all[7], "D:20240229123456Z");
        assert_eq!(all[6], "D:20200101000000Z");
        assert_eq!(all[0], "T");
    }

    /// REQ-MET-50
    #[test]
    fn set_metadata_writes_info_and_xmp_together() {
        let values = [
            "New & title".into(),
            "Ada".into(),
            "Subject".into(),
            "a, b".into(),
        ];
        let out = crate::set_metadata(&fixture("metadata.pdf"), &values).unwrap();
        let packet = xmp_packet(&out).unwrap();
        assert!(packet.starts_with("<?xpacket begin="));
        let mut reader = quick_xml::Reader::from_str(&packet);
        while !matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {}
        assert!(packet.contains("<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">New &amp; title</rdf:li></rdf:Alt></dc:title>"));
        assert!(packet.contains("<dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator>"));
        assert!(packet.contains("<dc:description>"));
        assert!(packet.contains("<pdf:Keywords>a, b</pdf:Keywords>"));
        assert!(packet.contains("<pdfaid:part>2</pdfaid:part>"));
        let mod_date = xmp_element(&packet, "xmp:ModifyDate");
        assert_eq!(mod_date.len(), 20);
        assert!(mod_date.ends_with('Z') && mod_date.as_bytes()[10] == b'T');
        assert!(properties(&out).unwrap().conflicts.is_empty());
    }

    /// REQ-MET-50
    #[test]
    fn set_metadata_removes_xmp_fields_with_empty_values() {
        let out = crate::set_metadata(&fixture("metadata.pdf"), &Default::default()).unwrap();
        let packet = xmp_packet(&out).unwrap();
        assert!(!packet.contains("<dc:title>"));
        assert!(!packet.contains("<dc:creator>"));
        assert!(packet.contains("<pdfaid:part>2</pdfaid:part>"));
    }

    /// REQ-MET-70
    #[test]
    fn xmp_packet_returns_raw_packet_or_empty_without_metadata() {
        assert!(xmp_packet(&fixture("metadata.pdf"))
            .unwrap()
            .contains("<dc:title>"));
        assert!(xmp_packet(&fixture("multipage.pdf")).unwrap().is_empty());
    }

    /// REQ-MET-20
    #[test]
    fn properties_report_tagged_state_and_claimed_pdfa_level() {
        let tagged = properties(&fixture("metadata.pdf")).unwrap();
        assert!(tagged.tagged);
        assert_eq!(tagged.pdfa, "2B");
        let plain = properties(&fixture("multipage.pdf")).unwrap();
        assert!(!plain.tagged);
        assert_eq!(plain.pdfa, "");
    }

    /// REQ-MET-30
    #[test]
    fn properties_list_info_and_xmp_values_that_differ() {
        let p = properties(&fixture("metadata.pdf")).unwrap();
        assert_eq!(
            p.conflicts,
            vec![
                Conflict {
                    field: "title",
                    info: "Info title".into(),
                    xmp: "XMP title".into(),
                },
                Conflict {
                    field: "author",
                    info: "Fixture".into(),
                    xmp: "XMP author".into(),
                },
            ]
        );
        assert!(properties(&fixture("multipage.pdf"))
            .unwrap()
            .conflicts
            .is_empty());
    }

    #[test]
    fn xmp_element_strips_containers_and_unescapes() {
        let xmp = "<dc:creator><rdf:Seq><rdf:li>A &amp; B</rdf:li></rdf:Seq></dc:creator>";
        assert_eq!(xmp_element(xmp, "dc:creator"), "A & B");
        assert_eq!(xmp_element(xmp, "dc:title"), "");
        assert_eq!(xmp_element("<pdf:Keywords/>", "pdf:Keywords"), "");
    }

    /// REQ-MET-10
    #[test]
    fn metadata_all_reads_eight_fields() {
        let mut doc = Document::load_mem(&fixture("multipage.pdf")).unwrap();
        let mut info = Dictionary::new();
        for (i, f) in ALL_FIELDS.iter().enumerate() {
            info.set(*f, Object::string_literal(format!("v{i}")));
        }
        let id = doc.add_object(info);
        doc.trailer.set("Info", id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let all = metadata_all(&bytes).unwrap();
        assert_eq!(
            all.to_vec(),
            (0..8).map(|i| format!("v{i}")).collect::<Vec<_>>()
        );
    }

    /// REQ-MET-20
    #[test]
    fn properties_report_pages_size_and_encryption() {
        let plain = fixture("multipage.pdf");
        let p = properties(&plain).unwrap();
        assert!(p.pages > 1);
        assert_eq!(p.file_size, plain.len());
        assert!(!p.encrypted);
        assert!(p.first_page_size.is_some());
        assert!(properties(&fixture("encrypted.pdf")).unwrap().encrypted);
        assert_eq!(
            xmp_value(
                "<pdfaid:part>2</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance>",
                "part"
            )
            .as_deref(),
            Some("2")
        );
    }
}
