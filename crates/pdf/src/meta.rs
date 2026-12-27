use crate::util::{bad, encode, ensure_info_dict, load_editable, read_info_fields, save_doc};
use crate::xmp::{sync_xmp, xmp_date, xmp_stream_id, xmp_text};
use annowltate_domain::Result;
use lopdf::{Document, Object};

pub const FIELDS: [&str; 4] = ["Title", "Author", "Subject", "Keywords"];

/// Returns Title, Author, Subject and Keywords; missing entries are empty.
pub fn metadata(bytes: &[u8]) -> Result<[String; 4]> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    Ok(read_info_fields(&doc, FIELDS))
}

/// REQ-MET-40, REQ-MET-50
/// Sets Title, Author, Subject and Keywords in the Info dictionary and the XMP packet; an empty value removes the entry.
pub fn set_metadata(bytes: &[u8], values: &[String; 4]) -> Result<Vec<u8>> {
    let mut doc = load_editable(bytes)?;
    let id = ensure_info_dict(&mut doc);
    let info = doc.get_dictionary_mut(id).map_err(bad)?;
    for (field, value) in FIELDS.iter().zip(values) {
        if value.is_empty() {
            info.remove(field.as_bytes());
        } else {
            info.set(*field, Object::string_literal(encode(value)));
        }
    }
    if let Some(sid) = xmp_stream_id(&doc) {
        let packet = xmp_text(&doc);
        if !packet.is_empty() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let synced = sync_xmp(&packet, values, &xmp_date(now))?;
            let stream = doc
                .get_object_mut(sid)
                .map_err(bad)?
                .as_stream_mut()
                .map_err(bad)?;
            stream.set_plain_content(synced.into_bytes());
        }
    }
    save_doc(doc)
}
