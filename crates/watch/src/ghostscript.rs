//! Ghostscript is AGPL: it runs only as an external process and is never linked.
use crate::fs::unique_temp_name;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const EXE: &str = if cfg!(windows) { "gswin64c.exe" } else { "gs" };
const GS_TIMEOUT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(20);

/// Ghostscript on PATH, or on macOS in the Homebrew folders that apps do not get on PATH.
#[allow(clippy::disallowed_methods)]
pub fn ghostscript() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::env::split_paths(&path);
    #[cfg(target_os = "macos")]
    let dirs = dirs.chain(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    dirs.map(|dir| dir.join(EXE)).find(|p| p.is_file())
}

fn ps_string(path: &Path) -> String {
    let s = path.to_string_lossy();
    let s = s
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)");
    format!("({s})")
}

/// Converts `pdf` to PDF/A-2b with `gs` and the sRGB `icc` profile as output intent.
#[allow(clippy::disallowed_methods)]
pub fn ghostscript_pdfa(gs: &Path, pdf: &[u8], icc: &[u8]) -> Result<Vec<u8>> {
    let dir = std::env::temp_dir().join(unique_temp_name("annowltate-gs-", ""));
    #[allow(unused_mut)]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir)?;
    let result = run(gs, &dir, pdf, icc);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[allow(clippy::disallowed_methods)]
fn run(gs: &Path, dir: &Path, pdf: &[u8], icc: &[u8]) -> Result<Vec<u8>> {
    let (input, profile, def, output) = (
        dir.join("in.pdf"),
        dir.join("srgb.icc"),
        dir.join("pdfa.ps"),
        dir.join("out.pdf"),
    );
    std::fs::write(&input, pdf)?;
    std::fs::write(&profile, icc)?;
    std::fs::write(
        &def,
        format!(
            "%!\n[/_objdef {{icc}} /type /stream /OBJ pdfmark\n\
[{{icc}} << /N 3 >> /PUT pdfmark\n\
[{{icc}} {} (r) file /PUT pdfmark\n\
[/_objdef {{intent}} /type /dict /OBJ pdfmark\n\
[{{intent}} << /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile {{icc}} \
/OutputConditionIdentifier (sRGB IEC61966-2.1) /Info (sRGB IEC61966-2.1) >> /PUT pdfmark\n\
[{{Catalog}} << /OutputIntents [ {{intent}} ] >> /PUT pdfmark\n",
            ps_string(&profile)
        ),
    )?;
    let mut child = Command::new(gs)
        .args([
            "-q",
            "-dPDFA=2",
            "-dBATCH",
            "-dNOPAUSE",
            "-dNOOUTERSAVE",
            "-dPDFACompatibilityPolicy=1",
            "-sColorConversionStrategy=RGB",
            "-sDEVICE=pdfwrite",
        ])
        .arg(format!("--permit-file-read={}", profile.display()))
        .arg(format!("-sOutputFile={}", output.display()))
        .arg(&def)
        .arg(&input)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr_pipe = child.stderr.take();
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = Instant::now() + GS_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stderr_reader.join();
                return Err(Error::new(ErrorKind::TimedOut, "ghostscript timed out"));
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stderr_reader.join();
                return Err(e);
            }
        }
    };
    let stderr = stderr_reader.join().unwrap_or_default();
    if !status.success() {
        return Err(Error::other(String::from_utf8_lossy(&stderr).into_owned()));
    }
    std::fs::read(&output)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    /// REQ-PDA-70: Ghostscript converts a document the built-in converter rejects.
    #[test]
    fn converts_with_ghostscript_when_installed() {
        let Some(gs) = ghostscript() else {
            eprintln!("ghostscript not installed, skipped");
            return;
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let pdf = std::fs::read(root.join("pdfa-candidate-unembedded.pdf")).unwrap();
        let out = ghostscript_pdfa(&gs, &pdf, b"not a profile, gs copies it as is").unwrap();
        assert!(out.starts_with(b"%PDF-"));
        assert!(out.windows(11).any(|w| w == b"pdfaid:part"));
    }
}
