use crate::annots::{bad, geometry, page_contents, page_resources};
use annowltate_domain::{DomainError, OcrWord, Result};
use lopdf::content::Operation;
use lopdf::{dictionary, Dictionary, Document, Object, Stream};

const FONT: &str = "AnnowltateOcr";
const AVERAGE_GLYPH: f32 = 0.5;

fn win_ansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect()
}

/// REQ-OCR-20, REQ-OCR-30
/// Adds the words as invisible text (render mode 3). `scale` is bitmap pixels per PDF point.
pub fn add_text_layer(bytes: &[u8], page: u32, words: &[OcrWord], scale: f32) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(bytes).map_err(bad)?;
    if doc.is_encrypted() {
        return Err(bad("encrypted"));
    }
    let page_id = *doc
        .get_pages()
        .get(&(page.saturating_add(1)))
        .ok_or(DomainError::PageOutOfRange)?;
    let g = geometry(&doc, page_id)?;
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
            vec![Object::string_literal(win_ansi(&w.text))],
        ));
    }
    ops.push(Operation::new("ET", vec![]));
    ops.push(Operation::new("Q", vec![]));
    let data = lopdf::content::Content { operations: ops }
        .encode()
        .map_err(bad)?;
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let mut resources = page_resources(&doc, page_id)?;
    let mut fonts = match resources.get(b"Font") {
        Ok(Object::Dictionary(d)) => d.clone(),
        Ok(Object::Reference(r)) => doc.get_dictionary(*r).map_err(bad)?.clone(),
        _ => Dictionary::new(),
    };
    fonts.set(FONT, font);
    resources.set("Font", fonts);
    let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    let layer = doc.add_object(Stream::new(
        Dictionary::new(),
        [b"\nQ\n".as_slice(), &data].concat(),
    ));
    let mut contents: Vec<Object> = vec![open.into()];
    contents.extend(page_contents(
        &doc,
        doc.get_dictionary(page_id).map_err(bad)?,
    ));
    contents.push(layer.into());
    let page_dict = doc.get_dictionary_mut(page_id).map_err(bad)?;
    page_dict.set("Contents", contents);
    page_dict.set("Resources", resources);
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(bad)?;
    Ok(out)
}
