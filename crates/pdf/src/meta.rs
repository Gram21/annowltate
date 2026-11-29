use annowltate_domain::{DomainError, Result};
use lopdf::{Dictionary, Document, IncrementalDocument, Object, ObjectId};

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

/// Returns Title, Author, Subject and Keywords; missing entries are empty.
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
    let changed: Vec<(ObjectId, Object)> = edited
        .objects
        .iter()
        .filter(|(id, obj)| {
            inc.get_prev_documents()
                .get_object(**id)
                .map_or(true, |old| old != *obj)
        })
        .map(|(id, obj)| (*id, obj.clone()))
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
    Ok(out)
}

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

/// Sets Title, Author, Subject and Keywords; an empty value removes the entry.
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
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}
