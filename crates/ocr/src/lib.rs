use annowltate_domain::{Bitmap, DomainError, Ocr, OcrWord, Result};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Runs the Tesseract command line tool. Input is a PNG on stdin, output is TSV on stdout, so no file is touched.
pub struct TesseractCli {
    pub exe: PathBuf,
    pub tessdata: Option<PathBuf>,
}

fn fail(e: impl std::fmt::Display) -> DomainError {
    DomainError::PdfInvalid(format!("ocr: {e}"))
}

fn encode_png(b: &Bitmap) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, b.width, b.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header()
        .map_err(fail)?
        .write_image_data(&b.rgba)
        .map_err(fail)?;
    Ok(out)
}

pub fn parse_tsv(tsv: &str) -> Vec<OcrWord> {
    tsv.lines()
        .filter_map(|line| {
            let c: Vec<&str> = line.splitn(12, '\t').collect();
            if c.len() < 12 || c[0] != "5" || c[10].parse::<f32>().ok()? < 0.0 {
                return None;
            }
            let text = c[11].trim();
            let n = |i: usize| c[i].parse::<f32>().ok();
            (!text.is_empty()).then(|| OcrWord {
                text: text.to_owned(),
                rect: [
                    n(6).unwrap_or(0.0),
                    n(7).unwrap_or(0.0),
                    n(8).unwrap_or(0.0),
                    n(9).unwrap_or(0.0),
                ],
            })
        })
        .collect()
}

impl Ocr for TesseractCli {
    fn recognize(&self, bitmap: &Bitmap, langs: &[String]) -> Result<Vec<OcrWord>> {
        if langs.is_empty()
            || langs
                .iter()
                .any(|l| !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        {
            return Err(fail("bad language"));
        }
        let png = encode_png(bitmap)?;
        let mut cmd = Command::new(&self.exe);
        cmd.args(["stdin", "stdout", "-l", &langs.join("+"), "tsv"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(dir) = &self.tessdata {
            cmd.env("TESSDATA_PREFIX", dir);
        }
        let mut child = cmd.spawn().map_err(fail)?;
        let mut stdin = child.stdin.take().ok_or_else(|| fail("stdin"))?;
        let writer = std::thread::spawn(move || stdin.write_all(&png));
        let out = child.wait_with_output().map_err(fail)?;
        let _ = writer.join();
        if !out.status.success() {
            return Err(fail("tesseract failed"));
        }
        Ok(parse_tsv(&String::from_utf8_lossy(&out.stdout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-OCR-10
    #[test]
    fn parses_word_rows_only() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                   4\t1\t1\t1\t1\t0\t5\t6\t70\t20\t-1\t\n\
                   5\t1\t1\t1\t1\t1\t10\t20\t30\t12\t96.5\tGröße\n\
                   5\t1\t1\t1\t1\t2\t50\t20\t30\t12\t-1\t \n";
        assert_eq!(
            parse_tsv(tsv),
            vec![OcrWord {
                text: "Größe".into(),
                rect: [10.0, 20.0, 30.0, 12.0]
            }]
        );
    }

    /// REQ-OCR-10
    #[test]
    fn rejects_bad_language_codes() {
        let t = TesseractCli {
            exe: "tesseract".into(),
            tessdata: None,
        };
        let b = Bitmap {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        assert!(t.recognize(&b, &["../x".into()]).is_err());
        assert!(t.recognize(&b, &[]).is_err());
    }
}
