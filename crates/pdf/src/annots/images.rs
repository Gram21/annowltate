use super::{push_annots, stamp, FLAG_PRINT};
use crate::geom::geometry;
use crate::util::{
    append_page_content, bad, load_editable, page_id, page_resources, pdf_nums, resource_subdict,
    save_doc,
};
use annowltate_domain::Result;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

const MAX_SIDE: u32 = 4096;

pub(super) struct Image {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) dict: Dictionary,
    pub(super) data: Vec<u8>,
    pub(super) alpha: Option<Vec<u8>>,
}

pub(super) fn jpeg(data: &[u8]) -> Result<Image> {
    let mut i = 2;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            return Err(bad("bad jpeg"));
        }
        let marker = data[i + 1];
        let len = usize::from(data[i + 2]) << 8 | usize::from(data[i + 3]);
        if matches!(marker, 0xC0..=0xC2) {
            let height = u32::from(data[i + 5]) << 8 | u32::from(data[i + 6]);
            let width = u32::from(data[i + 7]) << 8 | u32::from(data[i + 8]);
            let space = match data[i + 9] {
                1 => "DeviceGray",
                3 => "DeviceRGB",
                _ => return Err(bad("unsupported jpeg colors")),
            };
            return Ok(Image {
                width,
                height,
                dict: dictionary! { "Filter" => "DCTDecode", "ColorSpace" => space },
                data: data.to_vec(),
                alpha: None,
            });
        }
        i += 2 + len;
    }
    Err(bad("bad jpeg"))
}

pub(super) fn decode_png(data: &[u8]) -> Result<Image> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(bad)?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| bad("png size"))?];
    let info = reader.next_frame(&mut buf).map_err(bad)?;
    let px = &buf[..info.buffer_size()];
    let (rgb, alpha): (Vec<u8>, Option<Vec<u8>>) = match info.color_type {
        png::ColorType::Rgb => (px.to_vec(), None),
        png::ColorType::Rgba => (
            px.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
            Some(px.chunks(4).map(|p| p[3]).collect()),
        ),
        png::ColorType::Grayscale => (px.iter().flat_map(|&g| [g, g, g]).collect(), None),
        png::ColorType::GrayscaleAlpha => (
            px.chunks(2).flat_map(|p| [p[0], p[0], p[0]]).collect(),
            Some(px.chunks(2).map(|p| p[1]).collect()),
        ),
        png::ColorType::Indexed => return Err(bad("unsupported png")),
    };
    Ok(Image {
        width: info.width,
        height: info.height,
        dict: dictionary! { "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 },
        data: rgb,
        alpha: alpha.filter(|a| a.iter().any(|&v| v != 255)),
    })
}

/// Places an image (PNG or JPEG) as a stamp annotation, scaled to fit `rect` and kept at its aspect ratio.
pub fn add_image(
    bytes: &[u8],
    page: u32,
    rect: [f32; 4],
    image: &[u8],
    author: &str,
) -> Result<Vec<u8>> {
    place_image(bytes, page, rect, image, Some(author))
}

/// Draws an image into the page content itself. No annotation tool can select or remove it afterwards.
pub fn embed_image(bytes: &[u8], page: u32, rect: [f32; 4], image: &[u8]) -> Result<Vec<u8>> {
    place_image(bytes, page, rect, image, None)
}

/// REQ-SIG-110
fn embed_form(doc: &mut Document, pid: ObjectId, form: ObjectId) -> Result<()> {
    let mut resources = page_resources(doc, pid)?;
    let mut xobjects = resource_subdict(doc, &resources, b"XObject")?;
    let mut n = 0;
    let name = loop {
        let candidate = format!("AnnowltateSig{n}");
        if !xobjects.has(candidate.as_bytes()) {
            break candidate;
        }
        n += 1;
    };
    xobjects.set(name.as_bytes().to_vec(), form);
    resources.set("XObject", xobjects);
    append_page_content(doc, pid, format!("q /{name} Do Q\n").into_bytes())?;
    doc.get_dictionary_mut(pid)
        .map_err(bad)?
        .set("Resources", resources);
    Ok(())
}

fn place_image(
    bytes: &[u8],
    page: u32,
    rect: [f32; 4],
    image: &[u8],
    author: Option<&str>,
) -> Result<Vec<u8>> {
    let img = if image.starts_with(&[0x89, b'P', b'N', b'G']) {
        decode_png(image)?
    } else if image.starts_with(&[0xFF, 0xD8]) {
        jpeg(image)?
    } else {
        return Err(bad("unsupported image"));
    };
    if img.width == 0 || img.height == 0 || img.width > MAX_SIDE || img.height > MAX_SIDE {
        return Err(bad("image size"));
    }
    let mut doc = load_editable(bytes)?;
    let pid = page_id(&doc, page)?;
    let g = geometry(&doc, pid)?;
    let ratio = img.width as f32 / img.height as f32;
    let (bw, bh) = (rect[2].max(8.0), rect[3].max(8.0));
    let (w, h) = if bw / bh > ratio {
        (bh * ratio, bh)
    } else {
        (bw, bw / ratio)
    };
    let matrix = g.form_matrix(rect[0], rect[1], h);
    let mut xobj = img.dict;
    xobj.set("Type", "XObject");
    xobj.set("Subtype", "Image");
    xobj.set("Width", i64::from(img.width));
    xobj.set("Height", i64::from(img.height));
    if let Some(a) = img.alpha {
        let mask = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Image",
                "Width" => i64::from(img.width), "Height" => i64::from(img.height),
                "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
            },
            a,
        ));
        xobj.set("SMask", mask);
    }
    let image_id = doc.add_object(Stream::new(xobj, img.data));
    let ap = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), w.into(), h.into()],
            "Matrix" => pdf_nums(&matrix),
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
        },
        format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q").into_bytes(),
    ));
    let Some(author) = author else {
        embed_form(&mut doc, pid, ap)?;
        return save_doc(doc);
    };
    let mut d = dictionary! {
        "Type" => "Annot", "Subtype" => "Stamp", "F" => FLAG_PRINT,
        "Rect" => pdf_nums(&g.user_rect(rect[0], rect[1], w, h)),
        "Contents" => Object::string_literal(""),
        "AP" => dictionary! { "N" => ap },
    };
    stamp(&mut d, author);
    let annot = doc.add_object(d);
    push_annots(&mut doc, pid, &[annot])?;
    save_doc(doc)
}
