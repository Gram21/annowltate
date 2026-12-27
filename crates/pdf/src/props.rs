use crate::util::{
    bad, decode, deref_dict, ensure_info_dict, info_id, inherited, pdf_date_secs, read_info_fields,
    save_doc,
};
use crate::xmp::{xmp_element, xmp_text, xmp_value};
use annowltate_domain::Result;
use lopdf::{Document, Object, ObjectId};

pub(crate) const ALL_FIELDS: [&str; 8] = [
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
    Ok(read_info_fields(&doc, ALL_FIELDS))
}

/// Sets ModDate and keeps CreationDate; encrypted documents stay unchanged.
pub fn touch_mod_date(bytes: &[u8], unix_secs: u64) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Ok(bytes.to_vec());
    }
    let id = ensure_info_dict(&mut doc);
    doc.get_dictionary_mut(id)
        .map_err(bad)?
        .set("ModDate", Object::string_literal(pdf_date_secs(unix_secs)));
    save_doc(doc)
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

fn media_box(doc: &Document, id: ObjectId) -> Option<[f64; 2]> {
    let dict = doc.get_dictionary(id).ok()?;
    let arr = inherited(doc, dict, b"MediaBox")?.as_array().ok()?;
    let n: Vec<f64> = arr
        .iter()
        .filter_map(|o| o.as_float().ok().map(f64::from))
        .collect();
    (n.len() == 4).then(|| [(n[2] - n[0]).abs(), (n[3] - n[1]).abs()])
}

pub fn xmp_packet(bytes: &[u8]) -> Result<String> {
    Ok(xmp_text(&Document::load_mem(bytes).map_err(bad)?))
}

/// REQ-MET-20
pub fn properties(bytes: &[u8]) -> Result<Properties> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let pages = doc.get_pages();
    let catalog = doc.catalog().ok();
    let tagged = catalog
        .and_then(|c| c.get(b"MarkInfo").ok())
        .and_then(|o| deref_dict(&doc, o))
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
    use lopdf::Dictionary;

    fn fixture(name: &str) -> Vec<u8> {
        match name {
            "encrypted.pdf" => include_bytes!("../../../fixtures/encrypted.pdf").to_vec(),
            "metadata.pdf" => include_bytes!("../../../fixtures/metadata.pdf").to_vec(),
            _ => include_bytes!("../../../fixtures/multipage.pdf").to_vec(),
        }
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
