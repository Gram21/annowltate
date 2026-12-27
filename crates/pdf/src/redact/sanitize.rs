use super::drop_annots;
use crate::util::{load_editable, save_doc};
use annowltate_domain::Result;
use lopdf::{Dictionary, Object};

const SANITIZED_KEYS: [&[u8]; 7] = [
    b"AA",
    b"OpenAction",
    b"Metadata",
    b"AF",
    b"JS",
    b"JavaScript",
    b"EmbeddedFiles",
];

fn strip_keys(d: &mut Dictionary) {
    for key in SANITIZED_KEYS {
        d.remove(key);
    }
    if let Ok(Object::Dictionary(names)) = d.get_mut(b"Names") {
        for key in SANITIZED_KEYS {
            names.remove(key);
        }
    }
}

/// Removes JavaScript, embedded files, XMP metadata, document info and attachments from a document.
pub fn sanitize(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut doc = load_editable(bytes)?;
    for page_id in doc.get_pages().into_values().collect::<Vec<_>>() {
        drop_annots(&mut doc, page_id, |d| {
            d.and_then(|d| d.get(b"Subtype").ok())
                .and_then(|o| o.as_name().ok())
                .is_some_and(|n| n == b"FileAttachment")
        })?;
    }
    doc.trailer.remove(b"Info");
    for obj in doc.objects.values_mut() {
        match obj {
            Object::Dictionary(d) => strip_keys(d),
            Object::Stream(s) => strip_keys(&mut s.dict),
            _ => {}
        }
    }
    doc.prune_objects();
    save_doc(doc)
}
