use super::{drop_structure, unlink_annots};
use crate::util::{bad, load_editable, page_annots, page_id, save_doc};
use annowltate_domain::Result;
use lopdf::{dictionary, ObjectId, Stream};

/// REQ-PGE-280 Paints filled boxes into an RGBA bitmap. Rects are `[x, y, w, h]` in points, scaled by `scale`.
pub fn burn(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    scale: f32,
    rects: &[[f32; 4]],
    fill: [u8; 3],
) {
    let Some(needed) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
    else {
        return;
    };
    if rgba.len() < needed || !scale.is_finite() || scale <= 0.0 {
        return;
    }
    for r in rects {
        let x0 = ((r[0] * scale).floor().max(0.0) as u32).min(width);
        let y0 = ((r[1] * scale).floor().max(0.0) as u32).min(height);
        let x1 = (((r[0] + r[2]) * scale).ceil().max(0.0) as u32).min(width);
        let y1 = (((r[1] + r[3]) * scale).ceil().max(0.0) as u32).min(height);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[fill[0], fill[1], fill[2], 255]);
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
    if !scale.is_finite() || scale <= 0.0 {
        return Err(bad("scale"));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| bad("bitmap size"))?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err(bad("bitmap size"));
    }
    let mut doc = load_editable(bytes)?;
    let pid = page_id(&doc, page)?;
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
    let annot_ids: Vec<ObjectId> = page_annots(&doc, pid)
        .into_iter()
        .filter_map(|o| o.as_reference().ok())
        .collect();
    let (w, h) = (width as f32 / scale, height as f32 / scale);
    let contents = doc.add_object(Stream::new(
        dictionary! {},
        format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q").into_bytes(),
    ));
    let d = doc.get_dictionary_mut(pid).map_err(bad)?;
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
    unlink_annots(&mut doc, &annot_ids);
    drop_structure(&mut doc)?;
    doc.prune_objects();
    save_doc(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::nums;
    use lopdf::{Document, Object};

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

    /// REQ-PGE-290: a flattened page keeps the displayed size, and empty bitmaps or invalid scales are refused.
    #[test]
    fn flattened_page_keeps_display_size_and_checks_bitmap() {
        let src = secret_page(false);
        let rgba = vec![255u8; 400 * 200 * 4];
        let out = flatten_page(&src, 0, &rgba, 400, 200, 2.0).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
        let media = nums::<4>(page.get(b"MediaBox").unwrap().as_array().unwrap()).unwrap();
        assert_eq!(media, [0.0, 0.0, 200.0, 100.0]);
        assert!(flatten_page(&src, 0, &[], 0, 5, 1.0).is_err());
        assert!(flatten_page(&src, 0, &[], 5, 0, 1.0).is_err());
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(flatten_page(&src, 0, &rgba, 400, 200, scale).is_err());
        }
    }

    /// REQ-PGE-280: a box covers each pixel from its floored top left to its ceiled bottom right.
    #[test]
    fn burn_covers_pixels_touched_by_the_box() {
        let mut rgba = vec![0u8; 10 * 10 * 4];
        burn(&mut rgba, 10, 10, 2.0, &[[1.0, 1.0, 2.0, 2.0]], [9, 8, 7]);
        for y in 0..10u32 {
            for x in 0..10u32 {
                let i = ((y * 10 + x) * 4) as usize;
                let inside = (2..6).contains(&x) && (2..6).contains(&y);
                let want: [u8; 4] = if inside { [9, 8, 7, 255] } else { [0, 0, 0, 0] };
                assert_eq!(&rgba[i..i + 4], &want, "{x},{y}");
            }
        }
        // Short buffer never panics.
        let mut short = vec![0u8; 4];
        burn(&mut short, 10, 10, 2.0, &[[1.0, 1.0, 2.0, 2.0]], [9, 8, 7]);
    }
}
