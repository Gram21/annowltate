use crate::util::{bad, contains_bytes, looks_complete_pdf};
use annowltate_domain::Result;
use lopdf::xref::XrefEntry;
use lopdf::{Document, IncrementalDocument, Object, ObjectId};
use std::collections::BTreeMap;

pub fn has_digital_signature(bytes: &[u8]) -> Result<bool> {
    // Per ISO 32000-1 §12.8.1, signature /ByteRange dictionaries cannot reside in compressed /ObjStm streams.
    if looks_complete_pdf(bytes) && !contains_bytes(bytes, b"/ByteRange") {
        return Ok(false);
    }
    let doc = Document::load_mem(bytes).map_err(bad)?;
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
    let Some(tail) = out.get(xref..) else {
        return Ok(());
    };
    if !tail.starts_with(b"xref") {
        return Ok(());
    }
    let trailer = xref
        + tail
            .windows(7)
            .position(|w| w == b"trailer")
            .ok_or_else(|| bad("trailer"))?;
    fn next_str<'a>(tokens: &mut impl Iterator<Item = &'a [u8]>) -> Result<&'a str> {
        let bytes = tokens.next().ok_or_else(|| bad("xref"))?;
        std::str::from_utf8(bytes).map_err(bad)
    }
    let mut entries: BTreeMap<u32, (u64, u16, u8)> = BTreeMap::new();
    let mut tokens = out[xref + 4..trailer]
        .split(|b| b.is_ascii_whitespace())
        .filter(|t| !t.is_empty());
    while let Some(first_bytes) = tokens.next() {
        let first: u32 = std::str::from_utf8(first_bytes)
            .map_err(bad)?
            .parse()
            .map_err(bad)?;
        let count: u32 = next_str(&mut tokens)?.parse().map_err(bad)?;
        for id in first..first.saturating_add(count) {
            let offset: u64 = next_str(&mut tokens)?.parse().map_err(bad)?;
            let generation: u16 = next_str(&mut tokens)?.parse().map_err(bad)?;
            let kind = next_str(&mut tokens)?
                .as_bytes()
                .first()
                .copied()
                .ok_or_else(|| bad("xref"))?;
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
