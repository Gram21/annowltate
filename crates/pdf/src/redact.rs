use annowltate_domain::{DomainError, Result};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

fn bad(e: impl ToString) -> DomainError {
    DomainError::PdfInvalid(e.to_string())
}

/// Paints black boxes into an RGBA bitmap. Rects are `[x, y, w, h]` in points, scaled by `scale`.
pub fn burn(rgba: &mut [u8], width: u32, height: u32, scale: f32, rects: &[[f32; 4]]) {
    for r in rects {
        let x0 = ((r[0] * scale).floor().max(0.0) as u32).min(width);
        let y0 = ((r[1] * scale).floor().max(0.0) as u32).min(height);
        let x1 = (((r[0] + r[2]) * scale).ceil().max(0.0) as u32).min(width);
        let y1 = (((r[1] + r[3]) * scale).ceil().max(0.0) as u32).min(height);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
}

/// Replaces a page with an image of itself, so everything under a burned box is gone for good.
/// The page loses its text layer, links and annotations. `rgba` is the page as displayed.
pub fn flatten_page(
    bytes: &[u8],
    page: u32,
    rgba: &[u8],
    width: u32,
    height: u32,
    scale: f32,
) -> Result<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
        return Err(bad("bitmap size"));
    }
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    let page_id = *doc
        .get_pages()
        .get(&(page.saturating_add(1)))
        .ok_or(DomainError::PageOutOfRange)?;
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut image = Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image",
            "Width" => i64::from(width), "Height" => i64::from(height),
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        },
        rgb,
    );
    let _ = image.compress();
    let image_id = doc.add_object(image);
    let page_annots: Vec<ObjectId> = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Annots").ok())
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_array().ok())
        .into_iter()
        .flatten()
        .filter_map(|o| o.as_reference().ok())
        .collect();
    let (w, h) = (width as f32 / scale, height as f32 / scale);
    let contents = doc.add_object(Stream::new(
        dictionary! {},
        format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q").into_bytes(),
    ));
    let d = doc.get_dictionary_mut(page_id).map_err(bad)?;
    for key in [
        "CropBox", "BleedBox", "TrimBox", "ArtBox", "Rotate", "Annots", "AA", "Thumb", "B",
    ] {
        d.remove(key.as_bytes());
    }
    d.set("MediaBox", vec![0.into(), 0.into(), w.into(), h.into()]);
    d.set("Contents", contents);
    d.set(
        "Resources",
        dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
    );
    unlink_annots(&mut doc, &page_annots);
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}

fn unlink_annots(doc: &mut Document, annots: &[ObjectId]) {
    for obj in doc.objects.values_mut() {
        match obj {
            Object::Dictionary(d) => unlink_dict(d, annots),
            Object::Stream(s) => unlink_dict(&mut s.dict, annots),
            _ => {}
        }
    }
}

fn unlink_dict(dict: &mut Dictionary, annots: &[ObjectId]) {
    for key in [&b"Kids"[..], b"Fields"] {
        if let Ok(Object::Array(items)) = dict.get_mut(key) {
            items.retain(|o| !o.as_reference().is_ok_and(|r| annots.contains(&r)));
        }
    }
    if let Ok(Object::Dictionary(form)) = dict.get_mut(b"AcroForm") {
        unlink_dict(form, annots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Object;

    const SECRET: &str = "SECRET-4711";

    fn needles() -> Vec<Vec<u8>> {
        let hex: String = SECRET.bytes().map(|b| format!("{b:02X}")).collect();
        let utf16: Vec<u8> = SECRET.encode_utf16().flat_map(u16::to_be_bytes).collect();
        vec![SECRET.as_bytes().to_vec(), hex.into_bytes(), utf16]
    }

    fn secret_page(field: bool) -> Vec<u8> {
        let mut doc = Document::with_version("1.7");
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let mut content = Stream::new(
            dictionary! {},
            format!("BT /F1 24 Tf 20 60 Td ({SECRET}) Tj ET").into_bytes(),
        );
        let _ = content.compress();
        let contents = doc.add_object(content);
        let pages = doc.new_object_id();
        let page = doc.new_object_id();
        let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages };
        let mut page_dict = dictionary! {
            "Type" => "Page", "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
            "Contents" => contents,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        };
        if field {
            let widget = doc.add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal("f"),
                "V" => Object::string_literal(SECRET), "Rect" => vec![10.into(), 10.into(), 190.into(), 40.into()],
                "P" => page,
            });
            page_dict.set("Annots", vec![widget.into()]);
            catalog.set("AcroForm", dictionary! { "Fields" => vec![widget.into()] });
        }
        doc.objects.insert(page, page_dict.into());
        doc.objects.insert(
            pages,
            dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }.into(),
        );
        let catalog = doc.add_object(catalog);
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn leaks(bytes: &[u8]) -> bool {
        let mut doc = Document::load_mem(bytes).unwrap();
        doc.decompress();
        let mut raw = Vec::new();
        doc.save_to(&mut raw).unwrap();
        needles()
            .iter()
            .any(|n| raw.windows(n.len()).any(|w| w == n.as_slice()))
    }

    /// REQ-PGE-250, REQ-PGE-290: the saved bytes hold no text under the mark.
    fn flatten_fixture(src: &[u8]) -> Vec<u8> {
        let (w, h) = (200, 100);
        let rgba = vec![255u8; (w * h * 4) as usize];
        flatten_page(src, 0, &rgba, w, h, 1.0).unwrap()
    }

    /// REQ-PGE-250, REQ-PGE-290: the saved bytes hold no text under the mark.
    #[test]
    fn flattened_page_leaves_no_text_bytes() {
        let src = secret_page(false);
        assert!(leaks(&src), "fixture must contain the secret");
        assert!(!leaks(&flatten_fixture(&src)));
    }

    /// REQ-PGE-270: a form field on the redacted page keeps no value bytes.
    #[test]
    fn flattened_page_drops_field_values() {
        let src = secret_page(true);
        assert!(leaks(&src), "fixture must contain the secret");
        assert!(!leaks(&flatten_fixture(&src)));
    }
}
