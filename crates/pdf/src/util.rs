use annowltate_domain::{DomainError, Result};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const MAX_CONTENT: usize = 16 << 20;

/// Fast byte-substring search anchored on a rare byte of `needle` so LLVM vectorizes the scan
/// without stalling on frequent bytes like `/` in PDF content streams.
pub(crate) fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    let n = needle.len();
    if n == 0 {
        return true;
    }
    if n > haystack.len() {
        return false;
    }
    let anchor_idx = needle
        .iter()
        .enumerate()
        .skip(1)
        .find(|&(_, &b)| !b" /0123456789etaoinshrdluETBFSL".contains(&b))
        .map_or(n - 1, |(idx, _)| idx);
    let anchor = needle[anchor_idx];
    let limit = haystack.len() - (n - anchor_idx);
    let mut i = anchor_idx;
    while i <= limit {
        let Some(pos) = haystack[i..=limit].iter().position(|&b| b == anchor) else {
            return false;
        };
        let at = i + pos;
        let start = at - anchor_idx;
        if &haystack[start..start + n] == needle {
            return true;
        }
        i = at + 1;
    }
    false
}

/// Returns true when the byte slice has a PDF header near the start and an EOF marker near the end.
pub(crate) fn looks_complete_pdf(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    let tail = &bytes[bytes.len().saturating_sub(1024)..];
    contains_bytes(head, b"%PDF-") && contains_bytes(tail, b"%%EOF")
}

pub(crate) fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

pub(crate) fn load_editable(bytes: &[u8]) -> Result<Document> {
    let doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    Ok(doc)
}

pub(crate) fn save_doc(mut doc: Document) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}

pub(crate) fn page_id(doc: &Document, page: u32) -> Result<ObjectId> {
    doc.get_pages()
        .get(&page.saturating_add(1))
        .copied()
        .ok_or(DomainError::PageOutOfRange)
}

pub(crate) fn deref_dict<'a>(doc: &'a Document, v: &'a Object) -> Option<&'a Dictionary> {
    doc.dereference(v).ok()?.1.as_dict().ok()
}

pub(crate) fn field<'a>(doc: &'a Document, d: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    doc.dereference(d.get(key).ok()?).ok().map(|(_, o)| o)
}

pub(crate) fn inherited<'a>(
    doc: &'a Document,
    mut dict: &'a Dictionary,
    key: &[u8],
) -> Option<&'a Object> {
    for _ in 0..64 {
        if let Ok(o) = dict.get(key) {
            return doc.dereference(o).ok().map(|(_, o)| o);
        }
        dict = doc
            .get_dictionary(dict.get(b"Parent").ok()?.as_reference().ok()?)
            .ok()?;
    }
    None
}

pub(crate) fn page_resources(doc: &Document, page_id: ObjectId) -> Result<Dictionary> {
    let mut node = doc.get_dictionary(page_id).map_err(bad)?;
    for _ in 0..64 {
        if let Ok(o) = node.get(b"Resources") {
            let (_, o) = doc.dereference(o).map_err(bad)?;
            return Ok(o.as_dict().map_err(bad)?.clone());
        }
        let Ok(parent) = node.get(b"Parent").and_then(Object::as_reference) else {
            break;
        };
        node = doc.get_dictionary(parent).map_err(bad)?;
    }
    Ok(Dictionary::new())
}

pub(crate) fn page_resources_chain(doc: &Document, page: ObjectId) -> Vec<&Dictionary> {
    doc.get_page_resources(page)
        .map(|(direct, ids)| {
            direct
                .into_iter()
                .chain(ids.iter().filter_map(|id| doc.get_dictionary(*id).ok()))
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn page_annots(doc: &Document, page: ObjectId) -> Vec<Object> {
    doc.get_dictionary(page)
        .ok()
        .and_then(|p| field(doc, p, b"Annots"))
        .and_then(|o| o.as_array().ok())
        .cloned()
        .unwrap_or_default()
}

pub(crate) fn page_contents(doc: &Document, page: &Dictionary) -> Vec<Object> {
    match page.get(b"Contents") {
        Ok(Object::Array(a)) => a.clone(),
        Ok(o @ Object::Reference(r)) => match doc.get_object(*r) {
            Ok(Object::Array(a)) => a.clone(),
            _ => vec![o.clone()],
        },
        _ => Vec::new(),
    }
}

pub(crate) fn resource_subdict(
    doc: &Document,
    resources: &Dictionary,
    key: &[u8],
) -> Result<Dictionary> {
    Ok(match resources.get(key) {
        Ok(Object::Dictionary(d)) => d.clone(),
        Ok(Object::Reference(r)) => doc.get_dictionary(*r).map_err(bad)?.clone(),
        _ => Dictionary::new(),
    })
}

pub(crate) fn append_page_content(
    doc: &mut Document,
    page_id: ObjectId,
    body: Vec<u8>,
) -> Result<()> {
    let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    let tail = doc.add_object(Stream::new(
        Dictionary::new(),
        [b"\nQ\n".as_slice(), &body].concat(),
    ));
    let mut contents: Vec<Object> = vec![open.into()];
    contents.extend(page_contents(
        doc,
        doc.get_dictionary(page_id).map_err(bad)?,
    ));
    contents.push(tail.into());
    doc.get_dictionary_mut(page_id)
        .map_err(bad)?
        .set("Contents", contents);
    Ok(())
}

pub(crate) fn dict_floats(d: &Dictionary, key: &[u8]) -> Vec<f32> {
    match d.get(key) {
        Ok(Object::Array(a)) => a.iter().filter_map(|o| o.as_float().ok()).collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn dict_rect(d: &Dictionary, key: &[u8]) -> Option<[f32; 4]> {
    let [x0, y0, x1, y1]: [f32; 4] = dict_floats(d, key).try_into().ok()?;
    Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

pub(crate) fn nums<const N: usize>(items: &[Object]) -> Option<[f32; N]> {
    if items.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, o) in out.iter_mut().zip(items) {
        *slot = o.as_float().ok()?;
    }
    Some(out)
}

pub(crate) fn pdf_nums(v: &[f32]) -> Vec<Object> {
    v.iter().map(|&x| x.into()).collect()
}

pub(crate) fn helvetica_font() -> Dictionary {
    dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    }
}

pub(crate) fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    const K: f32 = 0.5523;
    format!(
        "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c h",
        cx + rx,
        cy,
        cx + rx,
        cy + K * ry,
        cx + K * rx,
        cy + ry,
        cx,
        cy + ry,
        cx - K * rx,
        cy + ry,
        cx - rx,
        cy + K * ry,
        cx - rx,
        cy,
        cx - rx,
        cy - K * ry,
        cx - K * rx,
        cy - ry,
        cx,
        cy - ry,
        cx + K * rx,
        cy - ry,
        cx + rx,
        cy - K * ry,
        cx + rx,
        cy,
    )
}

pub(crate) fn parse_da_font_size(da: &[u8]) -> Option<f32> {
    let words: Vec<&[u8]> = da.split(|c| c.is_ascii_whitespace()).collect();
    let at = words.iter().position(|w| *w == b"Tf")?;
    std::str::from_utf8(words.get(at.checked_sub(1)?)?)
        .ok()?
        .parse::<f32>()
        .ok()
}

/// REQ-FRM-110
pub(crate) fn pdf_string(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect()
}

pub(crate) fn escape(s: &[u8]) -> Vec<u8> {
    s.iter()
        .flat_map(|&b| match b {
            b'(' | b')' | b'\\' => vec![b'\\', b],
            b'\r' | b'\n' => vec![b' '],
            _ => vec![b],
        })
        .collect()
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

pub(crate) fn info_id(doc: &Document) -> Option<ObjectId> {
    doc.trailer.get(b"Info").ok()?.as_reference().ok()
}

pub(crate) fn ensure_info_dict(doc: &mut Document) -> ObjectId {
    match info_id(doc) {
        Some(id) => id,
        None => {
            let id = doc.add_object(Dictionary::new());
            doc.trailer.set("Info", id);
            id
        }
    }
}

pub(crate) fn read_info_fields<const N: usize>(doc: &Document, fields: [&str; N]) -> [String; N] {
    let info = info_id(doc).and_then(|id| doc.get_dictionary(id).ok());
    fields.map(|f| {
        info.and_then(|d| d.get(f.as_bytes()).ok())
            .and_then(|o| o.as_str().ok())
            .map(decode)
            .unwrap_or_default()
    })
}

pub(crate) fn utc_parts(unix_secs: u64) -> (i64, i64, i64, u64, u64, u64) {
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
    (year, month, day, rest / 3_600, rest % 3_600 / 60, rest % 60)
}

pub(crate) fn pdf_date_secs(unix_secs: u64) -> String {
    let (year, month, day, h, m, s) = utc_parts(unix_secs);
    format!("D:{year:04}{month:02}{day:02}{h:02}{m:02}{s:02}Z")
}

pub(crate) fn pdf_date_time(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    pdf_date_secs(secs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn pdf_date_formats_utc() {
        assert_eq!(pdf_date_secs(0), "D:19700101000000Z");
        assert_eq!(pdf_date_secs(1_709_210_096), "D:20240229123456Z");
    }

    /// REQ-ANN-110
    #[test]
    fn pdf_date_formats_utc_instants() {
        assert_eq!(pdf_date_time(UNIX_EPOCH), "D:19700101000000Z");
        let t = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(pdf_date_time(t), "D:20231114221320Z");
        let leap = UNIX_EPOCH + Duration::from_secs(1_709_164_800);
        assert_eq!(pdf_date_time(leap), "D:20240229000000Z");
    }

    /// REQ-ANN-110
    #[test]
    fn pdf_date_handles_month_ends_leap_centuries_and_2038() {
        let at = |secs: u64| pdf_date_time(UNIX_EPOCH + Duration::from_secs(secs));
        assert_eq!(at(946_684_799), "D:19991231235959Z");
        assert_eq!(at(946_684_800), "D:20000101000000Z");
        assert_eq!(at(951_782_400), "D:20000229000000Z");
        assert_eq!(at(951_868_800), "D:20000301000000Z");
        assert_eq!(at(978_307_199), "D:20001231235959Z");
        assert_eq!(at(4_107_542_400), "D:21000301000000Z");
        assert_eq!(at(2_147_483_648), "D:20380119031408Z");
    }

    #[test]
    fn ellipse_path_is_four_curves_starting_at_the_right_point() {
        let path = ellipse_path(10.0, 10.0, 5.0, 5.0);
        assert!(path.starts_with("15 10 m "));
        assert!(path.ends_with(" c h"));
        assert_eq!(path.matches(" c").count(), 4);
    }

    #[test]
    fn deref_dict_resolves_references_to_dictionaries_only() {
        let mut doc = Document::with_version("1.7");
        let id = doc.add_object(dictionary! { "Marker" => "referenced" });
        let direct = Object::Dictionary(dictionary! { "Marker" => "direct" });
        fn marker(d: &Dictionary) -> Option<&[u8]> {
            d.get(b"Marker").ok()?.as_name().ok()
        }
        assert_eq!(
            deref_dict(&doc, &direct).and_then(marker),
            Some(&b"direct"[..])
        );
        assert_eq!(
            deref_dict(&doc, &Object::Reference(id)).and_then(marker),
            Some(&b"referenced"[..])
        );
        assert!(deref_dict(&doc, &Object::Integer(1)).is_none());
    }
}
