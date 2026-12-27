use crate::util::{field, nums};
use lopdf::{Dictionary, Document, Object};
use std::collections::HashMap;

pub(super) const FALLBACK_FONT_EXTENT: [f32; 2] = [-0.3, 1.0];

pub(super) type Shaped = (Font, [f32; 2]);

pub(super) enum Font {
    Simple {
        first: u32,
        widths: Vec<f32>,
        missing: Option<f32>,
    },
    Cid {
        widths: HashMap<u32, f32>,
        dw: f32,
    },
}

impl Font {
    /// Splits a shown string into `(bytes, single_byte, width in 1/1000 em)` per glyph.
    pub(super) fn glyphs<'b>(&self, bytes: &'b [u8]) -> Option<Vec<(&'b [u8], bool, f32)>> {
        match self {
            Font::Simple {
                first,
                widths,
                missing,
            } => bytes
                .as_chunks::<1>()
                .0
                .iter()
                .map(|chunk| {
                    let b = chunk[0];
                    let w = u32::from(b)
                        .checked_sub(*first)
                        .and_then(|i| widths.get(i as usize))
                        .copied()
                        .or(*missing)?;
                    Some((chunk.as_slice(), true, w))
                })
                .collect(),
            Font::Cid { widths, dw } => {
                if !bytes.len().is_multiple_of(2) {
                    return None;
                }
                Some(
                    bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|chunk| {
                            let code = u32::from(u16::from_be_bytes(*chunk));
                            (
                                chunk.as_slice(),
                                false,
                                widths.get(&code).copied().unwrap_or(*dw),
                            )
                        })
                        .collect(),
                )
            }
        }
    }
}

pub(super) fn extent(doc: &Document, font: &Dictionary) -> [f32; 2] {
    field(doc, font, b"FontDescriptor")
        .and_then(|d| d.as_dict().ok())
        .and_then(|d| field(doc, d, b"FontBBox"))
        .and_then(|o| nums::<4>(o.as_array().ok()?))
        .map_or(FALLBACK_FONT_EXTENT, |[_, y0, _, y1]| {
            [
                (y0.min(y1) / 1000.0).min(FALLBACK_FONT_EXTENT[0]),
                (y0.max(y1) / 1000.0).max(FALLBACK_FONT_EXTENT[1]),
            ]
        })
}

pub(super) fn load_font(doc: &Document, dict: &Dictionary) -> Option<Shaped> {
    match dict.get(b"Subtype").ok()?.as_name().ok()? {
        b"Type1" | b"TrueType" | b"MMType1" => {
            let mut widths = field(doc, dict, b"Widths")?
                .as_array()
                .ok()?
                .iter()
                .map(|o| o.as_float().ok())
                .collect::<Option<Vec<f32>>>()?;
            let first = field(doc, dict, b"FirstChar")
                .and_then(|o| o.as_float().ok())
                .unwrap_or(0.0) as u32;
            let last = field(doc, dict, b"LastChar")
                .and_then(|o| o.as_float().ok())
                .unwrap_or(0.0) as u32;
            widths.truncate((last + 1).saturating_sub(first) as usize);
            let missing = field(doc, dict, b"FontDescriptor")
                .and_then(|d| d.as_dict().ok())
                .and_then(|d| field(doc, d, b"MissingWidth"))
                .and_then(|o| o.as_float().ok());
            Some((
                Font::Simple {
                    first,
                    widths,
                    missing,
                },
                extent(doc, dict),
            ))
        }
        b"Type0" => {
            if field(doc, dict, b"Encoding")?.as_name().ok()? != b"Identity-H" {
                return None;
            }
            let descendant = field(doc, dict, b"DescendantFonts")?
                .as_array()
                .ok()?
                .first()?;
            let cid = doc.dereference(descendant).ok()?.1.as_dict().ok()?;
            let dw = field(doc, cid, b"DW")
                .and_then(|o| o.as_float().ok())
                .unwrap_or(1000.0);
            let widths = cid_widths(doc, field(doc, cid, b"W")?)?;
            Some((Font::Cid { widths, dw }, extent(doc, cid)))
        }
        _ => None,
    }
}

pub(super) fn cid_widths(doc: &Document, w: &Object) -> Option<HashMap<u32, f32>> {
    let items = w.as_array().ok()?;
    let mut out = HashMap::new();
    let mut i = 0;
    while i < items.len() {
        let first = items[i].as_float().ok()? as u32;
        let next = doc.dereference(items.get(i + 1)?).ok()?.1;
        if let Ok(list) = next.as_array() {
            for (k, width) in list.iter().enumerate() {
                out.insert(first.checked_add(k as u32)?, width.as_float().ok()?);
            }
            i += 2;
        } else {
            let last = next.as_float().ok()? as u32;
            let width = items.get(i + 2)?.as_float().ok()?;
            if last < first || last - first > 65_535 {
                return None;
            }
            out.extend((first..=last).map(|c| (c, width)));
            i += 3;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    /// REQ-PGE-250: simple font widths cover only the codes from FirstChar to LastChar.
    #[test]
    fn simple_font_widths_stop_at_last_char() {
        let doc = Document::new();
        let dict = dictionary! {
            "Subtype" => "TrueType", "FirstChar" => 32, "LastChar" => 34,
            "Widths" => vec![500.into(); 10],
        };
        let (font, _) = load_font(&doc, &dict).unwrap();
        assert!(font.glyphs(&[32]).is_some());
        assert!(font.glyphs(&[34]).is_some());
        assert!(font.glyphs(&[35]).is_none());
    }

    /// REQ-PGE-250: composite fonts need Identity-H and take widths from the descendant font.
    #[test]
    fn composite_font_widths_come_from_the_descendant() {
        let doc = Document::new();
        let cid = dictionary! {
            "DW" => 900,
            "W" => vec![1.into(), Object::Array(vec![500.into(), 600.into()])],
        };
        let dict = dictionary! {
            "Subtype" => "Type0", "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Dictionary(cid)],
        };
        let (font, _) = load_font(&doc, &dict).unwrap();
        assert_eq!(
            font.glyphs(&[0, 1, 0, 3]),
            Some(vec![
                (&[0u8, 1][..], false, 500.0),
                (&[0u8, 3][..], false, 900.0)
            ])
        );
        assert!(font.glyphs(&[0, 1, 0]).is_none());
        let mut other = dict.clone();
        other.set("Encoding", "UniJIS-UCS2-H");
        assert!(load_font(&doc, &other).is_none());
    }

    /// REQ-PGE-250: CID width arrays accept the list form and the first-last form, within limits.
    #[test]
    fn cid_width_arrays_accept_lists_and_ranges() {
        let doc = Document::new();
        let widths = Object::Array(vec![
            1.into(),
            Object::Array(vec![500.into(), 600.into()]),
            10.into(),
            12.into(),
            700.into(),
            20.into(),
            Object::Array(vec![800.into()]),
            30.into(),
            30.into(),
            900.into(),
        ]);
        let want = HashMap::from([
            (1, 500.0),
            (2, 600.0),
            (10, 700.0),
            (11, 700.0),
            (12, 700.0),
            (20, 800.0),
            (30, 900.0),
        ]);
        assert_eq!(cid_widths(&doc, &widths), Some(want));
        let range =
            |first: i32, last: i32| Object::Array(vec![first.into(), last.into(), 500.into()]);
        for (first, last) in [(10, 5), (2, 70_002)] {
            assert!(cid_widths(&doc, &range(first, last)).is_none());
        }
        assert_eq!(
            cid_widths(&doc, &range(0, 65_535)).map(|m| m.len()),
            Some(65_536)
        );
        assert_eq!(
            cid_widths(&doc, &range(60_000, 70_000)).map(|m| m.len()),
            Some(10_001)
        );
    }

    /// REQ-PGE-250: glyph boxes use the font box, clamped to at least -0.3 and 1.0 em.
    #[test]
    fn glyph_box_uses_the_font_bounding_box() {
        let doc = Document::new();
        assert_eq!(extent(&doc, &dictionary! {}), FALLBACK_FONT_EXTENT);
        let tall = dictionary! {
            "FontDescriptor" => dictionary! {
                "FontBBox" => vec![0.into(), (-100).into(), 1000.into(), 2500.into()],
            },
        };
        assert_eq!(extent(&doc, &tall), [-0.3, 2.5]);
        let deep = dictionary! {
            "FontDescriptor" => dictionary! {
                "FontBBox" => vec![0.into(), (-2000).into(), 1000.into(), 500.into()],
            },
        };
        assert_eq!(extent(&doc, &deep), [-2.0, 1.0]);
    }
}
