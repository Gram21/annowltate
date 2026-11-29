use annowltate_domain::{DomainError, Result};
use lopdf::{dictionary, Document, Stream};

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
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}
