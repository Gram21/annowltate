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

pub type PageWords = (u32, Vec<OcrWord>);

pub fn recognize_pages(
    pages: &[u32],
    force: bool,
    cancelled: impl Fn() -> bool,
    mut has_text: impl FnMut(u32) -> Result<bool>,
    mut recognize: impl FnMut(u32) -> Result<Vec<OcrWord>>,
    mut progress: impl FnMut(usize, usize),
) -> Result<Vec<PageWords>> {
    let mut layers = Vec::new();
    for (i, &page) in pages.iter().enumerate() {
        if cancelled() {
            break;
        }
        if force || !has_text(page)? {
            layers.push((page, recognize(page)?));
        }
        progress(i + 1, pages.len());
    }
    Ok(layers)
}

pub fn select_languages(requested: &[String], available: &[String]) -> Vec<String> {
    requested
        .iter()
        .filter(|l| available.contains(l))
        .cloned()
        .collect()
}

pub fn language_codes(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut langs: Vec<String> = names
        .into_iter()
        .filter_map(|n| n.strip_suffix(".traineddata").map(str::to_owned))
        .filter(|l| l != "osd")
        .collect();
    langs.sort();
    langs
}

impl TesseractCli {
    pub fn languages(&self) -> Vec<String> {
        match &self.tessdata {
            Some(dir) => language_codes(
                std::fs::read_dir(dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok()),
            ),
            None => Command::new(&self.exe)
                .arg("--list-langs")
                .output()
                .map(|o| {
                    language_codes(
                        String::from_utf8_lossy(&o.stdout)
                            .lines()
                            .skip(1)
                            .map(|l| format!("{}.traineddata", l.trim())),
                    )
                })
                .unwrap_or_default(),
        }
    }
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
        cmd.args([
            "stdin",
            "stdout",
            "-l",
            &langs.join("+"),
            "-c",
            "tessedit_create_tsv=1",
            "-c",
            "tessedit_create_txt=0",
        ])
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

    fn word(t: &str) -> Vec<OcrWord> {
        vec![OcrWord {
            text: t.into(),
            rect: [0.0; 4],
        }]
    }

    /// REQ-OCR-10
    #[test]
    fn recognizes_only_the_given_pages() {
        let mut seen = Vec::new();
        let out = recognize_pages(
            &[1, 3],
            false,
            || false,
            |_| Ok(false),
            |p| {
                seen.push(p);
                Ok(word("a"))
            },
            |_, _| {},
        )
        .unwrap();
        assert_eq!(seen, vec![1, 3]);
        assert_eq!(out.iter().map(|l| l.0).collect::<Vec<_>>(), vec![1, 3]);
    }

    /// REQ-OCR-60
    #[test]
    fn skips_pages_with_text_unless_forced() {
        let run = |force| {
            recognize_pages(
                &[0, 1],
                force,
                || false,
                |p| Ok(p == 0),
                |_| Ok(word("a")),
                |_, _| {},
            )
            .unwrap()
            .len()
        };
        assert_eq!(run(false), 1);
        assert_eq!(run(true), 2);
    }

    /// REQ-OCR-70
    #[test]
    fn stops_after_the_current_page_on_cancel() {
        use std::cell::Cell;
        let cancel = Cell::new(false);
        let mut progress = Vec::new();
        let out = recognize_pages(
            &[0, 1, 2],
            false,
            || cancel.get(),
            |_| Ok(false),
            |p| {
                if p == 0 {
                    cancel.set(true);
                }
                Ok(word("a"))
            },
            |d, t| progress.push((d, t)),
        )
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(progress, vec![(1, 3)]);
    }

    /// REQ-OCR-40
    #[test]
    fn lists_bundled_languages_and_drops_unknown_ones() {
        let names = [
            "deu.traineddata",
            "eng.traineddata",
            "osd.traineddata",
            "notes.txt",
        ];
        let langs = language_codes(names.map(String::from));
        assert_eq!(langs, vec!["deu", "eng"]);
        let req = ["eng".to_string(), "fra".to_string()];
        assert_eq!(select_languages(&req, &langs), vec!["eng"]);
    }

    /// REQ-OCR-100
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn language_file_added_to_the_data_folder_is_offered() {
        let dir = std::env::temp_dir().join(format!("annowltate-ocr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cli = TesseractCli {
            exe: PathBuf::from("tesseract"),
            tessdata: Some(dir.clone()),
        };
        assert!(cli.languages().is_empty());
        std::fs::write(dir.join("fra.traineddata"), b"").unwrap();
        assert_eq!(cli.languages(), vec!["fra"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
