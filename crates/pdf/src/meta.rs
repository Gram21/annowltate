use crate::props;
use annowltate_domain::{DomainError, Result};
use lopdf::xref::XrefEntry;
use lopdf::{Dictionary, Document, IncrementalDocument, Object, ObjectId};
use std::collections::BTreeMap;

pub const FIELDS: [&str; 4] = ["Title", "Author", "Subject", "Keywords"];

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

pub(crate) fn decode(raw: &[u8]) -> String {
    if let Some(be) = raw.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = be
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        raw.iter().map(|&b| b as char).collect()
    }
}

pub(crate) fn encode(text: &str) -> Vec<u8> {
    if text.chars().all(|c| (c as u32) < 128) {
        return text.as_bytes().to_vec();
    }
    let mut out = vec![0xFE, 0xFF];
    out.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    out
}

pub(crate) fn info_id(doc: &Document) -> Option<lopdf::ObjectId> {
    doc.trailer.get(b"Info").ok()?.as_reference().ok()
}

pub fn has_digital_signature(bytes: &[u8]) -> Result<bool> {
    let doc = Document::load_mem(bytes).map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    Ok(doc.objects.values().any(|o| {
        o.as_dict()
            .is_ok_and(|d| d.has(b"ByteRange") && d.has(b"Contents"))
    }))
}

pub fn append_update(signed: &[u8], edited: &[u8]) -> Result<Vec<u8>> {
    if !has_digital_signature(signed)? {
        return Ok(edited.to_vec());
    }
    let mut inc = IncrementalDocument::load_from(signed).map_err(bad)?;
    let edited = Document::load_mem(edited).map_err(bad)?;
    let prev = inc.get_prev_documents();
    let changed: Vec<(ObjectId, Object)> = edited
        .objects
        .iter()
        .filter(|(id, obj)| prev.get_object(**id).map_or(true, |old| old != *obj))
        .map(|(id, obj)| (*id, obj.clone()))
        .collect();
    let freed: Vec<(u32, u16)> = prev
        .objects
        .iter()
        .filter(|(id, obj)| !edited.objects.contains_key(id) && !is_container(obj))
        .map(|(id, _)| {
            let generation = match prev.reference_table.get(id.0) {
                Some(XrefEntry::Normal { generation, .. }) => generation.saturating_add(1),
                _ => 1,
            };
            (id.0, generation)
        })
        .collect();
    for (id, obj) in changed {
        inc.new_document.set_object(id, obj);
    }
    for key in [&b"Root"[..], b"Info"] {
        if let Ok(value) = edited.trailer.get(key) {
            inc.new_document.trailer.set(key, value.clone());
        }
    }
    let mut out = Vec::new();
    inc.save_to(&mut out).map_err(bad)?;
    mark_free(&mut out, &freed)?;
    Ok(out)
}

/// Object streams and cross-reference streams are read through their container entries,
/// so the writer never frees them; their members are freed individually.
fn is_container(obj: &Object) -> bool {
    matches!(obj.type_name(), Ok(name) if name == b"ObjStm" || name == b"XRef")
}

/// lopdf only writes entries for objects it saves. Rewrites the classic xref table of an
/// incremental update so that `freed` objects get free entries. Cross-reference streams
/// are left as written; their freed objects stay unreferenced.
fn mark_free(out: &mut Vec<u8>, freed: &[(u32, u16)]) -> Result<()> {
    if freed.is_empty() {
        return Ok(());
    }
    let startxref = out
        .windows(9)
        .rposition(|w| w == b"startxref")
        .ok_or_else(|| bad("startxref"))?;
    let digits: String = out[startxref + 9..]
        .iter()
        .skip_while(|b| b.is_ascii_whitespace())
        .take_while(|b| b.is_ascii_digit())
        .map(|&b| b as char)
        .collect();
    let xref = digits.parse::<usize>().map_err(bad)?;
    if !out[xref..].starts_with(b"xref") {
        return Ok(());
    }
    let trailer = xref
        + out[xref..]
            .windows(7)
            .position(|w| w == b"trailer")
            .ok_or_else(|| bad("trailer"))?;
    let mut entries: BTreeMap<u32, (u64, u16, u8)> = BTreeMap::new();
    let mut tokens = out[xref + 4..trailer]
        .split(|b| b.is_ascii_whitespace())
        .filter(|t| !t.is_empty())
        .map(|t| std::str::from_utf8(t).map_err(bad));
    while let Some(first) = tokens.next() {
        let first: u32 = first?.parse().map_err(bad)?;
        let count: u32 = tokens
            .next()
            .ok_or_else(|| bad("xref"))?
            .map_err(bad)?
            .parse()
            .map_err(bad)?;
        for id in first..first + count {
            let offset = tokens
                .next()
                .ok_or_else(|| bad("xref"))?
                .map_err(bad)?
                .parse()
                .map_err(bad)?;
            let generation = tokens
                .next()
                .ok_or_else(|| bad("xref"))?
                .map_err(bad)?
                .parse()
                .map_err(bad)?;
            let kind = tokens
                .next()
                .ok_or_else(|| bad("xref"))?
                .map_err(bad)?
                .as_bytes()[0];
            entries.insert(id, (offset, generation, kind));
        }
    }
    for &(id, generation) in freed {
        entries.insert(id, (0, generation, b'f'));
    }
    entries.insert(0, (0, 65535, b'f'));
    let ids: Vec<u32> = entries.keys().copied().collect();
    let mut table = String::from("xref\n");
    let mut i = 0;
    while i < ids.len() {
        let mut j = i;
        while j + 1 < ids.len() && ids[j + 1] == ids[j] + 1 {
            j += 1;
        }
        table.push_str(&format!("{} {}\n", ids[i], j - i + 1));
        for id in &ids[i..=j] {
            let (offset, generation, kind) = entries[id];
            table.push_str(&format!("{offset:010} {generation:05} {} \n", kind as char));
        }
        i = j + 1;
    }
    let tail = out.split_off(trailer);
    out.truncate(xref);
    out.extend_from_slice(table.as_bytes());
    out.extend_from_slice(&tail);
    Ok(())
}

/// Returns Title, Author, Subject and Keywords; missing entries are empty.
pub fn metadata(bytes: &[u8]) -> Result<[String; 4]> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    let info = info_id(&doc).and_then(|id| doc.get_dictionary(id).ok());
    Ok(FIELDS.map(|f| {
        info.and_then(|d| d.get(f.as_bytes()).ok())
            .and_then(|o| o.as_str().ok())
            .map(decode)
            .unwrap_or_default()
    }))
}

/// REQ-MET-40, REQ-MET-50
/// Sets Title, Author, Subject and Keywords in the Info dictionary and the XMP packet; an empty value removes the entry.
pub fn set_metadata(bytes: &[u8], values: &[String; 4]) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    let id = match info_id(&doc) {
        Some(id) => id,
        None => {
            let id = doc.add_object(Dictionary::new());
            doc.trailer.set("Info", id);
            id
        }
    };
    let info = doc.get_dictionary_mut(id).map_err(bad)?;
    for (field, value) in FIELDS.iter().zip(values) {
        if value.is_empty() {
            info.remove(field.as_bytes());
        } else {
            info.set(*field, Object::string_literal(encode(value)));
        }
    }
    if let Some(sid) = props::xmp_stream_id(&doc) {
        let packet = props::xmp_text(&doc);
        if !packet.is_empty() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let synced = props::sync_xmp(&packet, values, &props::xmp_date(now))?;
            let stream = doc
                .get_object_mut(sid)
                .map_err(bad)?
                .as_stream_mut()
                .map_err(bad)?;
            stream.set_plain_content(synced.into_bytes());
        }
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}
