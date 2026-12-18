use annowltate_domain::{Bitmap, DomainError, Ocr, OcrWord, Result};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const TESSERACT_TIMEOUT: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_millis(20);

/// Runs the Tesseract command line tool. Input is a PNG on stdin, output is TSV on stdout, so no file is touched.
pub struct TesseractCli {
    pub exe: PathBuf,
    pub tessdata: PathBuf,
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

/// REQ-OCR-10, REQ-OCR-70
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
            match recognize(page) {
                Err(DomainError::OcrCancelled) => break,
                words => layers.push((page, words?)),
            }
        }
        progress(i + 1, pages.len());
    }
    Ok(layers)
}

/// REQ-OCR-40, REQ-OCR-150
pub fn check_languages(requested: &[String], available: &[String]) -> Result<()> {
    if !requested.is_empty() && requested.iter().all(|l| available.contains(l)) {
        Ok(())
    } else {
        Err(DomainError::OcrLanguageMissing)
    }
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

/// Collects stdout and waits for exit. On timeout or cancel the child is killed and reaped.
fn wait_or_kill(
    mut child: Child,
    timeout: Duration,
    cancelled: &dyn Fn() -> bool,
) -> Result<(bool, Vec<u8>)> {
    let mut stdout = child.stdout.take().ok_or_else(|| fail("stdout"))?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status.success()),
            Ok(None) if cancelled() => break Err(DomainError::OcrCancelled),
            Ok(None) if Instant::now() >= deadline => break Err(DomainError::OcrTimeout),
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => break Err(fail(e)),
        }
    };
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let out = reader.join().unwrap_or_default();
    Ok((outcome?, out))
}

impl TesseractCli {
    /// Like `Ocr::recognize`, but kills the engine process as soon as `cancelled` returns true.
    pub fn recognize_cancellable(
        &self,
        bitmap: &Bitmap,
        langs: &[String],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<OcrWord>> {
        self.run(bitmap, langs, TESSERACT_TIMEOUT, cancelled)
    }

    /// The engine and data under `root`, as laid out by `annowltate_watch::FsComponents`.
    pub fn installed(root: &Path) -> Result<Self> {
        let exe = annowltate_watch::existing_file(&annowltate_watch::engine_exe(root))
            .ok_or(DomainError::OcrNotInstalled)?;
        Ok(Self {
            exe,
            tessdata: annowltate_watch::tessdata_dir(root),
        })
    }

    pub fn languages(&self) -> Vec<String> {
        language_codes(annowltate_watch::file_names(&self.tessdata))
    }
}

impl Ocr for TesseractCli {
    fn recognize(&self, bitmap: &Bitmap, langs: &[String]) -> Result<Vec<OcrWord>> {
        self.recognize_cancellable(bitmap, langs, &|| false)
    }
}

impl TesseractCli {
    fn run(
        &self,
        bitmap: &Bitmap,
        langs: &[String],
        timeout: Duration,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<OcrWord>> {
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
        cmd.env("TESSDATA_PREFIX", &self.tessdata);
        let mut child = cmd.spawn().map_err(fail)?;
        let mut stdin = child.stdin.take().ok_or_else(|| fail("stdin"))?;
        let writer = std::thread::spawn(move || stdin.write_all(&png));
        let result = wait_or_kill(child, timeout, cancelled);
        let _ = writer.join();
        let (ok, stdout) = result?;
        if !ok {
            return Err(fail("tesseract failed"));
        }
        Ok(parse_tsv(&String::from_utf8_lossy(&stdout)))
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
            tessdata: PathBuf::new(),
        };
        let b = Bitmap {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        assert!(t.recognize(&b, &["../x".into()]).is_err());
        assert!(t.recognize(&b, &[]).is_err());
    }

    /// REQ-OCR-70
    #[test]
    fn kills_a_hanging_engine_on_timeout_and_cancel() {
        let spawn = || {
            Command::new("sleep")
                .arg("30")
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        };
        let start = Instant::now();
        let err = wait_or_kill(spawn(), Duration::from_millis(100), &|| false).unwrap_err();
        assert_eq!(err.code(), "ocr.timeout");
        let err = wait_or_kill(spawn(), Duration::from_secs(30), &|| true).unwrap_err();
        assert_eq!(err.code(), "ocr.cancelled");
        assert!(start.elapsed() < Duration::from_secs(5));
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
    fn lists_installed_languages_and_drops_unknown_ones() {
        let names = [
            "deu.traineddata",
            "eng.traineddata",
            "osd.traineddata",
            "notes.txt",
        ];
        let langs = language_codes(names.map(String::from));
        assert_eq!(langs, vec!["deu", "eng"]);
    }

    /// REQ-OCR-150
    #[test]
    fn a_requested_language_that_is_not_installed_fails_with_its_code() {
        let langs = ["deu".to_string(), "eng".to_string()];
        assert!(check_languages(&langs, &["eng".into(), "deu".into()]).is_ok());
        assert_eq!(
            check_languages(&["eng".into(), "fra".into()], &["eng".into()]),
            Err(DomainError::OcrLanguageMissing)
        );
        assert_eq!(
            check_languages(&[], &langs),
            Err(DomainError::OcrLanguageMissing)
        );
    }

    /// REQ-OCR-150
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn missing_engine_fails_with_its_code() {
        let dir =
            std::env::temp_dir().join(format!("annowltate-ocr-missing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            TesseractCli::installed(&dir).err(),
            Some(DomainError::OcrNotInstalled)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// REQ-OCR-100
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn language_file_added_to_the_data_folder_is_offered() {
        let dir = std::env::temp_dir().join(format!("annowltate-ocr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cli = TesseractCli {
            exe: PathBuf::from("tesseract"),
            tessdata: dir.clone(),
        };
        assert!(cli.languages().is_empty());
        std::fs::write(dir.join("fra.traineddata"), b"").unwrap();
        assert_eq!(cli.languages(), vec!["fra"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
