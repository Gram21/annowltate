//! Character-index text selection. Indices count every character of the page text, as pdfium does.
use crate::pdfium_util::{page_geometry, page_of, shown};
use annowltate_domain::{DocId, DomainError, Result, TextSpan, TextUnit, TextWord};
use pdfium_render::prelude::*;
use std::collections::{HashMap, VecDeque};

const GLYPH_CACHE_MAX_PAGES: usize = 16;

#[derive(Default)]
pub(crate) struct GlyphCache {
    entries: HashMap<(DocId, u32), Vec<Option<Glyph>>>,
    order: VecDeque<(DocId, u32)>,
}

impl GlyphCache {
    fn get_or_load<'a>(
        &mut self,
        docs: &HashMap<DocId, PdfDocument<'a>>,
        id: DocId,
        page: u32,
    ) -> Result<&[Option<Glyph>]> {
        let key = (id, page);
        if self.entries.contains_key(&key) {
            self.order.retain(|k| *k != key);
            self.order.push_back(key);
            return Ok(self.entries[&key].as_slice());
        }
        let pdf_page = page_of(docs.get(&id).ok_or(DomainError::UnknownDoc)?, page)?;
        let loaded = glyphs(&pdf_page)?;
        while self.entries.len() >= GLYPH_CACHE_MAX_PAGES {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        self.entries.insert(key, loaded);
        self.order.push_back(key);
        Ok(self.entries[&key].as_slice())
    }

    pub(crate) fn invalidate_doc(&mut self, doc: DocId) {
        self.entries.retain(|k, _| k.0 != doc);
        self.order.retain(|k| k.0 != doc);
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    ch: char,
    rect: Option<[f32; 4]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Alnum,
    Space,
    Other,
}

fn glyphs(page: &PdfPage) -> Result<Vec<Option<Glyph>>> {
    let g = page_geometry(page)?;
    let text = page
        .text()
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    Ok(text
        .chars()
        .iter()
        .map(|ch| {
            let c = ch.unicode_char().filter(|c| !c.is_control())?;
            let rect = ch.loose_bounds().ok().map(|b| shown(&g, b));
            Some(Glyph { ch: c, rect })
        })
        .collect())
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

fn union_rect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn to_xywh([l, t, r, b]: [f32; 4]) -> [f32; 4] {
    [l, t, r - l, b - t]
}

fn char_class(c: char) -> CharClass {
    if c.is_alphanumeric() {
        CharClass::Alnum
    } else if c.is_whitespace() {
        CharClass::Space
    } else {
        CharClass::Other
    }
}

fn char_at_in(glyphs: &[Option<Glyph>], p: [f32; 2]) -> Option<u32> {
    let mut best: Option<((f32, f32), u32)> = None;
    for (i, g) in glyphs.iter().enumerate() {
        let Some([l, t, r, b]) = g.as_ref().and_then(|g| g.rect).filter(|&r| !empty(r)) else {
            continue;
        };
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
            let Some(rect) = g.rect.filter(|&r| !empty(r)) else {
                text.push(g.ch);
                continue;
            };
            let same = prev.is_some_and(|p| same_line(p, rect));
            if prev.is_some() && !same {
                text.push('\n');
            }
            text.push(g.ch);
            match lines.last_mut() {
                Some(line) if same => *line = union_rect(*line, rect),
                _ => lines.push(rect),
            }
            prev = Some(rect);
        }
    }
    let rects = lines.into_iter().map(to_xywh).collect();
    TextSpan { text, rects, count }
}

/// REQ-VIW-285: words of the page. A word ends at white space, at a character without a box, where the next
/// character starts another line or runs backwards, and at a gap wider than half the character height, so
/// text of two columns never joins.
fn words_in(glyphs: &[Option<Glyph>]) -> Vec<TextWord> {
    let mut out = Vec::new();
    let mut word: Option<(String, [f32; 4])> = None;
    let flush = |word: &mut Option<(String, [f32; 4])>, out: &mut Vec<TextWord>| {
        if let Some((text, rect)) = word.take() {
            out.push(TextWord {
                text,
                rect: to_xywh(rect),
            });
        }
    };
    for g in glyphs {
        let Some((ch, rect)) = g
            .filter(|g| !g.ch.is_whitespace())
            .and_then(|g| Some((g.ch, g.rect.filter(|&r| !empty(r))?)))
        else {
            flush(&mut word, &mut out);
            continue;
        };
        let joins = word.as_ref().is_some_and(|(_, w)| {
            let height = rect[3] - rect[1];
            same_line(*w, rect) && rect[0] >= w[0] && rect[0] - w[2] <= height / 2.0
        });
        if !joins {
            flush(&mut word, &mut out);
        }
        match &mut word {
            Some((text, w)) => {
                text.push(ch);
                *w = union_rect(*w, rect);
            }
            None => word = Some((ch.to_string(), rect)),
        }
    }
    flush(&mut word, &mut out);
    out
}

fn unit_bounds_in(glyphs: &[Option<Glyph>], index: u32, unit: TextUnit) -> Option<[u32; 2]> {
    let i = index as usize;
    let seed = glyphs.get(i)?.as_ref()?;
    let seed_rect = seed.rect.unwrap_or([0.0; 4]);
    let member = |g: &Glyph| match unit {
        TextUnit::Word => char_class(g.ch) == char_class(seed.ch),
        TextUnit::Line => g.rect.is_none_or(|r| empty(r) || same_line(seed_rect, r)),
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

pub(crate) fn snap_text(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &mut GlyphCache,
    id: DocId,
    page: u32,
    rect: [f32; 4],
) -> Result<Vec<[f32; 4]>> {
    let glyphs = cache.get_or_load(docs, id, page)?;
    let (x0, x1, y0, y1) = (rect[0], rect[0] + rect[2], rect[1], rect[1] + rect[3]);
    let mut lines: Vec<[f32; 4]> = Vec::new();
    let mut open = false;
    for g in glyphs {
        let Some(r @ [l, t, rt, bt]) = g.and_then(|g| g.rect) else {
            open = false;
            continue;
        };
        let (cx, cy) = ((l + rt) / 2.0, (t + bt) / 2.0);
        if rt <= l || !(x0..=x1).contains(&cx) || !(y0..=y1).contains(&cy) {
            open = false;
            continue;
        }
        match lines.last_mut() {
            Some(line) if open && (cy > line[1] && cy < line[3]) => *line = union_rect(*line, r),
            _ => lines.push(r),
        }
        open = true;
    }
    Ok(lines.into_iter().map(to_xywh).collect())
}

pub(crate) fn text_in(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &mut GlyphCache,
    id: DocId,
    page: u32,
    rect: [f32; 4],
) -> Result<String> {
    let bounded: Vec<(char, [f32; 4])> = cache
        .get_or_load(docs, id, page)?
        .iter()
        .flatten()
        .filter_map(|g| Some((g.ch, g.rect?)))
        .collect();
    let pick: Vec<(char, [f32; 4])> = if rect[2] == 0.0 && rect[3] == 0.0 {
        let (px, py) = (rect[0], rect[1]);
        let Some(at) = bounded.iter().position(|&(c, r)| {
            (r[0]..=r[2]).contains(&px) && (r[1]..=r[3]).contains(&py) && !c.is_whitespace()
        }) else {
            return Ok(String::new());
        };
        let stops = |&(c, r): &(char, [f32; 4])| c.is_whitespace() || !(r[1]..=r[3]).contains(&py);
        let start = bounded[..at].iter().rposition(stops).map_or(0, |i| i + 1);
        let end = bounded[at..]
            .iter()
            .position(stops)
            .map_or(bounded.len(), |i| at + i);
        bounded[start..end].to_vec()
    } else {
        let (x0, x1, y0, y1) = (rect[0], rect[0] + rect[2], rect[1], rect[1] + rect[3]);
        bounded
            .into_iter()
            .filter(|&(_, r)| {
                let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                (x0..=x1).contains(&cx) && (y0..=y1).contains(&cy)
            })
            .collect()
    };
    let mut out = String::new();
    let mut line_y: Option<f32> = None;
    for (c, r) in pick {
        let cy = center_y(r);
        if let Some(prev) = line_y {
            if (cy - prev).abs() > (r[3] - r[1]) / 2.0 {
                out.push('\n');
            }
        }
        line_y = Some(cy);
        out.push(c);
    }
    Ok(out)
}

pub(crate) fn char_at(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &mut GlyphCache,
    id: DocId,
    page: u32,
    point: [f32; 2],
) -> Result<Option<u32>> {
    Ok(char_at_in(cache.get_or_load(docs, id, page)?, point))
}

pub(crate) fn text_span(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &mut GlyphCache,
    id: DocId,
    page: u32,
    start: u32,
    end: u32,
) -> Result<TextSpan> {
    Ok(span_in(cache.get_or_load(docs, id, page)?, start, end))
}

pub(crate) fn text_words(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &mut GlyphCache,
    id: DocId,
    page: u32,
) -> Result<Vec<TextWord>> {
    Ok(words_in(cache.get_or_load(docs, id, page)?))
}

pub(crate) fn unit_bounds(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &mut GlyphCache,
    id: DocId,
    page: u32,
    index: u32,
    unit: TextUnit,
) -> Result<Option<[u32; 2]>> {
    Ok(unit_bounds_in(
        cache.get_or_load(docs, id, page)?,
        index,
        unit,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{engine, fixture};
    use crate::PdfiumEngine;
    use annowltate_domain::PdfEngine;

    fn open(id: u64) -> (PdfiumEngine, [f32; 4]) {
        let e = engine();
        e.open(DocId(id), 1, "m", fixture("multipage.pdf").into())
            .unwrap();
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
                rect: Some([x, y, x + 5.0, y + 10.0]),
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
