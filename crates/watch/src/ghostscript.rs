//! Ghostscript is AGPL: it runs only as an external process and is never linked.
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const EXE: &str = if cfg!(windows) { "gswin64c.exe" } else { "gs" };

/// Ghostscript on PATH, or in the Homebrew folders that macOS apps do not get on PATH.
#[allow(clippy::disallowed_methods)]
pub fn ghostscript() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from))
        .map(|dir| dir.join(EXE))
        .find(|p| p.is_file())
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
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("annowltate-gs-{}-{nanos}", std::process::id()));
    let result = run(gs, &dir, pdf, icc);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[allow(clippy::disallowed_methods)]
fn run(gs: &Path, dir: &Path, pdf: &[u8], icc: &[u8]) -> Result<Vec<u8>> {
    std::fs::create_dir(dir)?;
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
    let out = Command::new(gs)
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
        .output()?;
    if !out.status.success() {
        return Err(Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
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
