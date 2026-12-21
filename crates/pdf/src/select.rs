//! Character-index text selection. Indices count every character of the page text, as pdfium does.
use annowltate_domain::{DocId, DomainError, Result, TextSpan, TextUnit, TextWord};
use pdfium_render::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Glyph {
    ch: char,
    rect: [f32; 4],
}

fn glyphs(page: &PdfPage) -> Result<Vec<Option<Glyph>>> {
    let g = crate::page_geometry(page)?;
    let text = page
        .text()
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    Ok(text
        .chars()
        .iter()
        .map(|ch| {
            let c = ch.unicode_char().filter(|c| !c.is_control())?;
            let rect = ch.loose_bounds().map_or([0.0; 4], |b| crate::shown(&g, b));
            Some(Glyph { ch: c, rect })
        })
        .collect())
}

fn page_of<'a>(doc: &PdfDocument<'a>, page: u32) -> Result<PdfPage<'a>> {
    let index = i32::try_from(page).map_err(|_| DomainError::PageOutOfRange)?;
    doc.pages()
        .get(index)
        .map_err(|_| DomainError::PageOutOfRange)
}

fn empty(r: [f32; 4]) -> bool {
    r[2] <= r[0] || r[3] <= r[1]
}

fn center_y(r: [f32; 4]) -> f32 {
    (r[1] + r[3]) / 2.0
}

fn same_line(seed: [f32; 4], other: [f32; 4]) -> bool {
    (center_y(seed) - center_y(other)).abs() <= (seed[3] - seed[1]) / 2.0
}

fn class(c: char) -> u8 {
    if c.is_alphanumeric() {
        0
    } else if c.is_whitespace() {
        1
    } else {
        2
    }
}

fn char_at_in(glyphs: &[Option<Glyph>], p: [f32; 2]) -> Option<u32> {
    let mut best: Option<((f32, f32), u32)> = None;
    for (i, g) in glyphs.iter().enumerate() {
        let Some(g) = g.as_ref().filter(|g| !empty(g.rect)) else {
            continue;
        };
        let [l, t, r, b] = g.rect;
        let dx = (l - p[0]).max(0.0).max(p[0] - r);
        let dy = (t - p[1]).max(0.0).max(p[1] - b);
        match best {
            Some((key, _)) if key <= (dy, dx) => {}
            _ => best = Some(((dy, dx), i as u32)),
        }
    }
    best.map(|(_, i)| i)
}

fn span_in(glyphs: &[Option<Glyph>], start: u32, end: u32) -> TextSpan {
    let count = glyphs.len() as u32;
    let mut text = String::new();
    let mut lines: Vec<[f32; 4]> = Vec::new();
    let mut prev: Option<[f32; 4]> = None;
    let to = (end as usize).min(glyphs.len().saturating_sub(1));
    let from = start as usize;
    if from <= to && from < glyphs.len() {
        for g in glyphs[from..=to].iter().flatten() {
            if empty(g.rect) {
                text.push(g.ch);
                continue;
            }
            let same = prev.is_some_and(|p| same_line(p, g.rect));
            if prev.is_some() && !same {
                text.push('\n');
            }
            text.push(g.ch);
            match lines.last_mut() {
                Some(line) if same => {
                    line[0] = line[0].min(g.rect[0]);
                    line[1] = line[1].min(g.rect[1]);
                    line[2] = line[2].max(g.rect[2]);
                    line[3] = line[3].max(g.rect[3]);
                }
                _ => lines.push(g.rect),
            }
            prev = Some(g.rect);
        }
    }
    let rects = lines
        .into_iter()
        .map(|[l, t, r, b]| [l, t, r - l, b - t])
        .collect();
    TextSpan { text, rects, count }
}

/// REQ-VIW-285: words of the page. A word ends at white space, at a character without a box, where the next
/// character starts another line or runs backwards, and at a gap wider than half the character height, so
/// text of two columns never joins.
fn words_in(glyphs: &[Option<Glyph>]) -> Vec<TextWord> {
    let mut out = Vec::new();
    let mut word: Option<(String, [f32; 4])> = None;
    let flush = |word: &mut Option<(String, [f32; 4])>, out: &mut Vec<TextWord>| {
        if let Some((text, [l, t, r, b])) = word.take() {
            out.push(TextWord {
                text,
                rect: [l, t, r - l, b - t],
            });
        }
    };
    for g in glyphs {
        let Some(g) = g.filter(|g| !empty(g.rect) && !g.ch.is_whitespace()) else {
            flush(&mut word, &mut out);
            continue;
        };
        let joins = word.as_ref().is_some_and(|(_, w)| {
            let height = g.rect[3] - g.rect[1];
            same_line(*w, g.rect) && g.rect[0] >= w[0] && g.rect[0] - w[2] <= height / 2.0
        });
        if !joins {
            flush(&mut word, &mut out);
        }
        match &mut word {
            Some((text, w)) => {
                text.push(g.ch);
                *w = [
                    w[0].min(g.rect[0]),
                    w[1].min(g.rect[1]),
                    w[2].max(g.rect[2]),
                    w[3].max(g.rect[3]),
                ];
            }
            None => word = Some((g.ch.to_string(), g.rect)),
        }
    }
    flush(&mut word, &mut out);
    out
}

fn unit_bounds_in(glyphs: &[Option<Glyph>], index: u32, unit: TextUnit) -> Option<[u32; 2]> {
    let i = index as usize;
    let seed = glyphs.get(i)?.as_ref()?;
    let member = |g: &Glyph| match unit {
        TextUnit::Word => class(g.ch) == class(seed.ch),
        TextUnit::Line => empty(g.rect) || same_line(seed.rect, g.rect),
    };
    let mut lo = i;
    while lo > 0 && glyphs[lo - 1].as_ref().is_some_and(member) {
        lo -= 1;
    }
    let mut hi = i;
    while hi + 1 < glyphs.len() && glyphs[hi + 1].as_ref().is_some_and(member) {
        hi += 1;
    }
    Some([lo as u32, hi as u32])
}

pub fn char_at(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
    point: [f32; 2],
) -> Result<Option<u32>> {
    let page = page_of(docs.get(&id).ok_or(DomainError::UnknownDoc)?, page)?;
    Ok(char_at_in(&glyphs(&page)?, point))
}

pub fn text_span(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
    start: u32,
    end: u32,
) -> Result<TextSpan> {
    let page = page_of(docs.get(&id).ok_or(DomainError::UnknownDoc)?, page)?;
    Ok(span_in(&glyphs(&page)?, start, end))
}

pub fn text_words(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
) -> Result<Vec<TextWord>> {
    let page = page_of(docs.get(&id).ok_or(DomainError::UnknownDoc)?, page)?;
    Ok(words_in(&glyphs(&page)?))
}

pub fn unit_bounds(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
    index: u32,
    unit: TextUnit,
) -> Result<Option<[u32; 2]>> {
    let page = page_of(docs.get(&id).ok_or(DomainError::UnknownDoc)?, page)?;
    Ok(unit_bounds_in(&glyphs(&page)?, index, unit))
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use crate::PdfiumEngine;
    use annowltate_domain::PdfEngine;
    use std::path::Path;

    fn open(id: u64) -> (PdfiumEngine, [f32; 4]) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(id), 1, "m", bytes.into()).unwrap();
        let hit = e.search(DocId(id), "body text", false).unwrap()[0].rects[0];
        (e, hit)
    }

    /// REQ-VIW-315
    #[test]
    fn hit_test_returns_the_character_under_the_point() {
        let (e, hit) = open(900);
        let mid = hit[1] + hit[3] / 2.0;
        let b = e
            .char_at(DocId(900), 1, [hit[0] + 1.0, mid])
            .unwrap()
            .unwrap();
        assert_eq!(
            e.text_span(DocId(900), 1, b, b + 8).unwrap().text,
            "Body text"
        );
        let end = e.char_at(DocId(900), 1, [590.0, mid]).unwrap().unwrap();
        assert_eq!(e.text_span(DocId(900), 1, end, end).unwrap().text, ".");
    }

    /// REQ-VIW-315
    #[test]
    fn text_span_gives_lines_and_char_count() {
        let (e, _) = open(901);
        let all = e.text_span(DocId(901), 1, 0, u32::MAX).unwrap();
        assert_eq!(all.text, "Page 2 of 4\nBody text of page 2.");
        assert_eq!(all.rects.len(), 2);
        assert_eq!(all.count, 33);
        let past = e.text_span(DocId(901), 1, 40, u32::MAX).unwrap();
        assert!(past.text.is_empty() && past.rects.is_empty());
        assert!(e.text_span(DocId(901), 9, 0, 1).is_err());
    }

    /// REQ-VIW-315
    #[test]
    fn unit_bounds_expand_to_word_and_line() {
        let (e, hit) = open(902);
        let b = e
            .char_at(DocId(902), 1, [hit[0] + 1.0, hit[1] + hit[3] / 2.0])
            .unwrap()
            .unwrap();
        let word = e
            .unit_bounds(DocId(902), 1, b + 1, TextUnit::Word)
            .unwrap()
            .unwrap();
        assert_eq!(
            e.text_span(DocId(902), 1, word[0], word[1]).unwrap().text,
            "Body"
        );
        let line = e
            .unit_bounds(DocId(902), 1, b, TextUnit::Line)
            .unwrap()
            .unwrap();
        assert_eq!(
            e.text_span(DocId(902), 1, line[0], line[1])
                .unwrap()
                .text
                .trim(),
            "Body text of page 2."
        );
    }

    /// REQ-VIW-285: a word ends at a space, at a new line and at a gap as wide as a column gutter.
    #[test]
    fn words_split_at_spaces_lines_and_gutters() {
        let g = |ch: char, x: f32, y: f32| {
            Some(Glyph {
                ch,
                rect: [x, y, x + 5.0, y + 10.0],
            })
        };
        let glyphs = [
            g('a', 0.0, 0.0),
            g('b', 5.0, 0.0),
            g(' ', 10.0, 0.0),
            g('c', 15.0, 0.0),
            g('d', 60.0, 0.0),
            g('e', 0.0, 20.0),
            None,
            g('f', 5.0, 20.0),
        ];
        let words = words_in(&glyphs);
        let texts: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["ab", "c", "d", "e", "f"]);
        assert_eq!(words[0].rect, [0.0, 0.0, 10.0, 10.0]);
    }
}
