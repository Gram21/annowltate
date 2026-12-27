use crate::geom::geometry;
use crate::util::{
    append_page_content, bad, helvetica_font, load_editable, page_id, page_resources, pdf_string,
    resource_subdict, save_doc,
};
use annowltate_domain::{OcrWord, Result};
use lopdf::content::Operation;
use lopdf::Object;

const FONT: &str = "AnnowltateOcr";
const AVERAGE_GLYPH: f32 = 0.5;

/// REQ-OCR-20, REQ-OCR-30
/// Adds the words as invisible text (render mode 3). `scale` is bitmap pixels per PDF point.
pub fn add_text_layer(bytes: &[u8], page: u32, words: &[OcrWord], scale: f32) -> Result<Vec<u8>> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(bad("scale"));
    }
    let mut doc = load_editable(bytes)?;
    let pid = page_id(&doc, page)?;
    let g = geometry(&doc, pid)?;
    let mut ops = vec![
        Operation::new("q", vec![]),
        Operation::new("BT", vec![]),
        Operation::new("Tr", vec![3.into()]),
    ];
    for w in words {
        let [x, y, bw, bh] = w.rect.map(|v| v / scale);
        let size = (bh * 0.85).max(1.0);
        let chars = w.text.chars().count().max(1) as f32;
        // ponytail: Helvetica average glyph width, selection boxes are approximate; real metrics if needed
        let tz = (100.0 * bw / (chars * AVERAGE_GLYPH * size)).clamp(10.0, 1000.0);
        let tm = g.form_matrix(x, y, bh * 0.8);
        ops.push(Operation::new("Tf", vec![FONT.into(), size.into()]));
        ops.push(Operation::new("Tz", vec![tz.into()]));
        ops.push(Operation::new("Tm", tm.iter().map(|&v| v.into()).collect()));
        ops.push(Operation::new(
            "Tj",
            vec![Object::string_literal(pdf_string(&w.text))],
        ));
    }
    ops.push(Operation::new("ET", vec![]));
    ops.push(Operation::new("Q", vec![]));
    let data = lopdf::content::Content { operations: ops }
        .encode()
        .map_err(bad)?;
    let font = doc.add_object(helvetica_font());
    let mut resources = page_resources(&doc, pid)?;
    let mut fonts = resource_subdict(&doc, &resources, b"Font")?;
    fonts.set(FONT, font);
    resources.set("Font", fonts);
    append_page_content(&mut doc, pid, data)?;
    doc.get_dictionary_mut(pid)
        .map_err(bad)?
        .set("Resources", resources);
    save_doc(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_positive_or_non_finite_scale() {
        let bytes = include_bytes!("../../../fixtures/multipage.pdf");
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(add_text_layer(bytes, 0, &[], scale).is_err());
        }
    }
}
