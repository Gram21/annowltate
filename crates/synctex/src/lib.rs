//! SyncTeX adapter for the port `SourceMap`. Reads `.synctex.gz` or plain `.synctex` bytes. No file access here.
use annowltate_domain::{DomainError, Result, SourceLocation, SourceMap, SyncTarget};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// TeX scaled points per PDF point, as in SyncTeX viewers (72.27 pt per inch to 72 bp per inch).
const SP_PER_POINT: f64 = 65781.76;

/// Upper bound for decompressed SyncTeX data, against gzip bombs.
const MAX_SYNCTEX_BYTES: u64 = 512 << 20;

struct BoxRecord {
    page: u32,
    input: u32,
    line: u32,
    rect: [f32; 4],
}

struct Parsed {
    inputs: Vec<(u32, PathBuf)>,
    boxes: Vec<BoxRecord>,
}

fn invalid(detail: impl Into<String>) -> DomainError {
    DomainError::SyncTexInvalid(detail.into())
}

fn text_of(data: &[u8], limit: u64) -> Result<String> {
    if data.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(data)
            .take(limit + 1)
            .read_to_end(&mut out)
            .map_err(|e| invalid(e.to_string()))?;
        if out.len() as u64 > limit {
            return Err(invalid("decompressed SyncTeX data too large"));
        }
        return Ok(String::from_utf8_lossy(&out).into_owned());
    }
    if data.len() as u64 > limit {
        return Err(invalid("SyncTeX data too large"));
    }
    Ok(String::from_utf8_lossy(data).into_owned())
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T> {
    s.trim()
        .parse()
        .map_err(|_| invalid(format!("bad number {s:?}")))
}

fn parse_box_record(page: u32, line: &str, unit: f64, x_off: f64, y_off: f64) -> Result<BoxRecord> {
    let mut parts = line[1..].split(':');
    let (Some(tag), Some(at)) = (parts.next(), parts.next()) else {
        return Err(invalid("bad box record"));
    };
    let (input, src_line) = tag.split_once(',').ok_or_else(|| invalid("bad box tag"))?;
    let (h, v) = at
        .split_once(',')
        .ok_or_else(|| invalid("bad box position"))?;
    let dims = parts
        .next()
        .unwrap_or("")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(num::<f64>)
        .collect::<Result<Vec<_>>>()?;
    let dim = |i: usize| dims.get(i).copied().unwrap_or(0.0);
    let to_pt = |sp: f64, off: f64| ((sp + off) * unit / SP_PER_POINT) as f32;
    let (w, ht, dp) = (dim(0), dim(1), dim(2));
    Ok(BoxRecord {
        page,
        input: num(input)?,
        line: num(src_line)?,
        rect: [
            to_pt(num(h)?, x_off),
            to_pt(num(v)?, y_off) - to_pt(ht, 0.0),
            to_pt(w, 0.0),
            to_pt(ht + dp, 0.0),
        ],
    })
}

fn parse(data: &[u8]) -> Result<Parsed> {
    let text = text_of(data, MAX_SYNCTEX_BYTES)?;
    if !text.starts_with("SyncTeX Version:") || !text.lines().any(|l| l == "Post scriptum:") {
        return Err(invalid("truncated or not a SyncTeX file"));
    }
    let (mut unit, mut x_off, mut y_off) = (1.0_f64, 0.0_f64, 0.0_f64);
    let mut inputs = Vec::new();
    let mut boxes = Vec::new();
    let mut page: Option<u32> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Input:") {
            let (id, path) = rest
                .split_once(':')
                .ok_or_else(|| invalid("bad Input record"))?;
            inputs.push((num(id)?, PathBuf::from(path)));
        } else if let Some(rest) = line.strip_prefix("Unit:") {
            unit = num(rest)?;
        } else if let Some(rest) = line.strip_prefix("X Offset:") {
            x_off = num(rest)?;
        } else if let Some(rest) = line.strip_prefix("Y Offset:") {
            y_off = num(rest)?;
        } else if let Some(rest) = line.strip_prefix('{') {
            page = Some(num::<u32>(rest)?.saturating_sub(1));
        } else if line.starts_with('}') {
            page = None;
        } else if let (Some(page), true) =
            (page, line.starts_with(['[', '(', 'h', 'v', 'x', 'g', 'k']))
        {
            boxes.push(parse_box_record(page, line, unit, x_off, y_off)?);
        }
    }
    Ok(Parsed { inputs, boxes })
}

/// Lexical normalization of `.` and `..`. No file access.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                None | Some(Component::ParentDir | Component::CurDir) => {
                    out.push(c.as_os_str());
                }
            },
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn normalized_equal(a: &Path, b: &Path) -> bool {
    if cfg!(any(target_os = "macos", windows)) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

#[cfg(test)]
fn same_source(a: &Path, b: &Path) -> bool {
    normalized_equal(&normalize(a), &normalize(b))
}

fn contains(rect: [f32; 4], x: f32, y: f32) -> bool {
    x >= rect[0] && x <= rect[0] + rect[2] && y >= rect[1] && y <= rect[1] + rect[3]
}

#[derive(Debug, Default)]
pub struct SyncTexParser;

impl SourceMap for SyncTexParser {
    // ponytail: parses the whole file per query; cache the parse per document if large files feel slow.
    fn forward(
        &self,
        data: &[u8],
        pdf_dir: &Path,
        source: &Path,
        line: u32,
    ) -> Result<Option<SyncTarget>> {
        let parsed = parse(data)?;
        let target = normalize(&pdf_dir.join(source));
        let ids: Vec<u32> = parsed
            .inputs
            .iter()
            .filter(|(_, path)| normalized_equal(&normalize(&pdf_dir.join(path)), &target))
            .map(|(id, _)| *id)
            .collect();
        Ok(parsed
            .boxes
            .iter()
            .find(|b| b.line == line && ids.contains(&b.input))
            .map(|b| SyncTarget {
                page: b.page,
                rect: b.rect,
            }))
    }

    fn inverse(
        &self,
        data: &[u8],
        pdf_dir: &Path,
        page: u32,
        x: f32,
        y: f32,
    ) -> Result<Option<SourceLocation>> {
        let parsed = parse(data)?;
        let hit = parsed
            .boxes
            .iter()
            .filter(|b| b.page == page && contains(b.rect, x, y))
            .filter_map(|b| {
                let path = parsed
                    .inputs
                    .iter()
                    .find(|(id, _)| *id == b.input)?
                    .1
                    .as_path();
                Some((b, path))
            })
            .min_by(|(a, _), (b, _)| (a.rect[2] * a.rect[3]).total_cmp(&(b.rect[2] * b.rect[3])));
        Ok(hit.map(|(b, path)| SourceLocation {
            file: normalize(&pdf_dir.join(path)),
            line: b.line,
            column: 0,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use annowltate_domain::SourceFiles;

    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/synctex");

    fn fixture() -> Vec<u8> {
        annowltate_watch::FsSource
            .read_all(&Path::new(DIR).join("main.synctex.gz"))
            .unwrap()
    }

    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.05)
    }

    /// REQ-SYN-10
    #[test]
    fn forward_gives_the_first_box_of_the_line() {
        let target = SyncTexParser
            .forward(&fixture(), Path::new(DIR), Path::new("main.tex"), 3)
            .unwrap()
            .unwrap();
        assert_eq!(target.page, 0);
        assert!(
            near(target.rect, [133.77, 124.80, 343.71, 9.96]),
            "{:?}",
            target.rect
        );
    }

    /// REQ-SYN-100
    #[test]
    fn source_paths_are_resolved_against_the_pdf_folder() {
        let hit = |source: &str| {
            SyncTexParser
                .forward(&fixture(), Path::new(DIR), Path::new(source), 2)
                .unwrap()
        };
        assert!(hit("./chapter.tex").is_some());
        assert!(hit("sub/../chapter.tex").is_some());
        assert!(hit("./sub/../../synctex/./chapter.tex").is_some());
        assert!(hit("main.tex").is_none());
    }

    /// REQ-SYN-100
    #[test]
    fn source_comparison_normalizes_dot_segments() {
        assert!(same_source(
            Path::new("/a/./b/../c.tex"),
            Path::new("/a/c.tex")
        ));
        assert!(!same_source(Path::new("/a/c.tex"), Path::new("/a/d.tex")));
    }

    /// REQ-SYN-110
    #[test]
    fn unknown_line_has_no_target() {
        assert_eq!(
            SyncTexParser
                .forward(&fixture(), Path::new(DIR), Path::new("main.tex"), 999)
                .unwrap(),
            None
        );
    }

    /// REQ-SYN-50
    #[test]
    fn inverse_finds_the_innermost_box_at_a_point() {
        let at = SyncTexParser
            .forward(&fixture(), Path::new(DIR), Path::new("main.tex"), 3)
            .unwrap()
            .unwrap();
        let [x, y, w, h] = at.rect;
        let loc = SyncTexParser
            .inverse(&fixture(), Path::new(DIR), 0, x + 1.0, y + h / 2.0)
            .unwrap()
            .unwrap();
        assert_eq!(loc.file, normalize(&Path::new(DIR).join("main.tex")));
        assert_eq!(loc.line, 3);
        assert_eq!(loc.column, 0);
        assert!(x + w > x);
    }

    /// REQ-SYN-50
    #[test]
    fn inverse_outside_every_box_gives_nothing() {
        assert_eq!(
            SyncTexParser
                .inverse(&fixture(), Path::new(DIR), 0, 1.0, 1.0)
                .unwrap(),
            None
        );
    }

    /// REQ-SYN-130
    #[test]
    fn truncated_file_is_reported_as_damaged() {
        let full = fixture();
        let cut = &full[..full.len() / 2];
        let err = SyncTexParser
            .forward(cut, Path::new(DIR), Path::new("main.tex"), 3)
            .unwrap_err();
        assert_eq!(err.code(), "synctex.invalid");
    }

    /// REQ-SYN-130
    #[test]
    fn plain_file_without_postscript_is_reported_as_damaged() {
        let plain = text_of(&fixture(), MAX_SYNCTEX_BYTES).unwrap();
        let cut = plain.replace("Post scriptum:", "");
        let err = SyncTexParser
            .inverse(cut.as_bytes(), Path::new(DIR), 0, 140.0, 130.0)
            .unwrap_err();
        assert_eq!(err.code(), "synctex.invalid");
    }

    /// REQ-SYN-130
    #[test]
    fn plain_and_gzip_files_give_the_same_answer() {
        let plain = text_of(&fixture(), MAX_SYNCTEX_BYTES).unwrap();
        let a = SyncTexParser
            .forward(plain.as_bytes(), Path::new(DIR), Path::new("main.tex"), 3)
            .unwrap();
        let b = SyncTexParser
            .forward(&fixture(), Path::new(DIR), Path::new("main.tex"), 3)
            .unwrap();
        assert_eq!(a, b);
    }

    /// REQ-SYN-130: gzip data that expands past the limit is rejected, not read to the end.
    #[test]
    fn oversized_gzip_is_rejected() {
        use std::io::Write;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        enc.write_all(&[b'x'; 1000]).unwrap();
        let gz = enc.finish().unwrap();
        assert_eq!(text_of(&gz, 1000).unwrap().len(), 1000);
        assert_eq!(text_of(&gz, 999).unwrap_err().code(), "synctex.invalid");
        assert_eq!(
            text_of(&[b'x'; 1000], 999).unwrap_err().code(),
            "synctex.invalid"
        );
    }

    #[test]
    fn normalize_preserves_leading_parent_dirs() {
        assert_eq!(normalize(Path::new("../a/b.tex")), Path::new("../a/b.tex"));
        assert_eq!(normalize(Path::new("a/../../b.tex")), Path::new("../b.tex"));
        assert_eq!(normalize(Path::new("/a/../../b.tex")), Path::new("/b.tex"));
    }
}
