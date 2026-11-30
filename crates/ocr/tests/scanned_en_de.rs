#![allow(clippy::disallowed_methods)]

use annowltate_domain::{Bitmap, Ocr, OcrWord};
use annowltate_ocr::TesseractCli;
use lopdf::{Document, Object, Stream};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bundled() -> Option<TesseractCli> {
    let dir = root().join("vendor/tesseract/current");
    let exe = dir.join("bin/tesseract");
    let data = dir.join("tessdata");
    if !exe.exists()
        || !data.join("eng.traineddata").exists()
        || !data.join("deu.traineddata").exists()
    {
        eprintln!("bundled tesseract missing, test skipped (run make tesseract)");
        return None;
    }
    Some(TesseractCli {
        exe,
        tessdata: Some(data),
    })
}

fn pages() -> Vec<Bitmap> {
    let doc = Document::load(root().join("fixtures/scanned-en-de.pdf")).unwrap();
    doc.objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"))
        .map(to_bitmap)
        .collect()
}

fn to_bitmap(s: &Stream) -> Bitmap {
    let dim = |k: &[u8]| s.dict.get(k).unwrap().as_i64().unwrap() as u32;
    let gray = s.decompressed_content().unwrap();
    Bitmap {
        width: dim(b"Width"),
        height: dim(b"Height"),
        rgba: gray.iter().flat_map(|&g| [g, g, g, 255]).collect(),
    }
}

fn normalize(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

fn ground_truth() -> Vec<String> {
    std::fs::read_to_string(root().join("fixtures/scanned-en-de.txt"))
        .unwrap()
        .split_whitespace()
        .map(normalize)
        .filter(|w| !w.is_empty())
        .collect()
}

fn recognize_all(cli: &impl Ocr) -> Vec<String> {
    let langs = ["eng".to_string(), "deu".to_string()];
    pages()
        .iter()
        .flat_map(|p| cli.recognize(p, &langs).unwrap())
        .map(|w: OcrWord| normalize(&w.text))
        .collect()
}

fn recall(truth: &[String], found: &[String]) -> f32 {
    let mut pool: HashMap<&str, usize> = HashMap::new();
    for w in found {
        *pool.entry(w.as_str()).or_default() += 1;
    }
    let hit = truth
        .iter()
        .filter(|w| match pool.get_mut(w.as_str()) {
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        })
        .count();
    hit as f32 / truth.len() as f32
}

/// REQ-OCR-40, REQ-OCR-50
#[test]
fn recognizes_at_least_95_percent_of_the_ground_truth_words() {
    let Some(cli) = bundled() else { return };
    let truth = ground_truth();
    assert!(!truth.is_empty());
    let r = recall(&truth, &recognize_all(&cli));
    assert!(r >= 0.95, "word recall {r:.3} is below 0.95");
}

/// REQ-OCR-90
#[cfg(target_os = "macos")]
#[test]
fn recognizes_with_the_network_denied() {
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let Some(bundled) = bundled() else { return };
    let profile = "(version 1)(allow default)(deny network*)";
    let dir = std::env::temp_dir().join(format!("annowltate-offline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            let _ = s.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n");
        }
    });
    let curl = |sandboxed: bool| {
        let mut cmd = Command::new(if sandboxed {
            "/usr/bin/sandbox-exec"
        } else {
            "/usr/bin/curl"
        });
        if sandboxed {
            cmd.args(["-p", profile, "/usr/bin/curl"]);
        }
        cmd.args(["-s", "--max-time", "5", &url])
            .status()
            .unwrap()
            .success()
    };
    assert!(curl(false), "control: curl must reach the local listener");
    assert!(!curl(true), "sandbox must block the network");

    let wrapper = dir.join("tesseract-offline");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nexec /usr/bin/sandbox-exec -p '{profile}' '{}' \"$@\"\n",
            bundled.exe.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let cli = TesseractCli {
        exe: wrapper,
        tessdata: bundled.tessdata.clone(),
    };
    let r = recall(&ground_truth(), &recognize_all(&cli));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(r >= 0.95, "offline word recall {r:.3} is below 0.95");
}
