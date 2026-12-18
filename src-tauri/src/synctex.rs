use crate::{open_path, owner_of, require_authorized, App, IpcError};
use annowltate_domain::{
    DocId, DomainError, SettingsStore, SourceFiles, SourceLocation, SourceMap,
};
use annowltate_synctex::SyncTexParser;
use annowltate_watch::{existing_file, synctex_file, FsSource};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

pub struct ForwardRequest {
    pub tex: PathBuf,
    pub line: u32,
    pub pdf: PathBuf,
}

/// `<tex>:<line>[:<column>]`. The column is parsed and dropped: SyncTeX stores no columns.
fn parse_spec(spec: &str) -> Option<(PathBuf, u32)> {
    let num = |s: &str| s.parse::<u32>().ok();
    let mut parts = spec.rsplitn(3, ':');
    let (last, mid, rest) = (parts.next()?, parts.next(), parts.next());
    match (mid, rest) {
        (Some(line), Some(tex)) if num(last).is_some() && num(line).is_some() => {
            Some((PathBuf::from(tex), num(line)?))
        }
        _ => {
            let (tex, line) = spec.rsplit_once(':')?;
            Some((PathBuf::from(tex), num(line)?))
        }
    }
}

/// `argv` as the process or the single-instance callback sees it: `[program, "--synctex-forward", spec, pdf]`.
pub fn forward_request(argv: &[String]) -> Option<ForwardRequest> {
    if argv.get(1).map(String::as_str) != Some("--synctex-forward") {
        return None;
    }
    let (tex, line) = parse_spec(argv.get(2)?)?;
    Some(ForwardRequest {
        tex,
        line,
        pdf: argv.get(3)?.into(),
    })
}

/// Replaces `%f`, `%l`, `%c` in one pass, so a file name with `%l` stays unchanged.
fn fill(arg: &str, file: &Path, line: u32, column: u32) -> String {
    let mut out = String::new();
    let mut rest = arg;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let (value, len) = match tail.as_bytes().get(1) {
            Some(b'f') => (file.to_string_lossy().into_owned(), 2),
            Some(b'l') => (line.to_string(), 2),
            Some(b'c') => (column.to_string(), 2),
            _ => ("%".to_owned(), 1),
        };
        out.push_str(&value);
        rest = &tail[len..];
    }
    out.push_str(rest);
    out
}

/// Starts the editor without a shell: `template[0]` is the program, the rest are arguments.
fn run_editor(template: &[String], loc: &SourceLocation) -> Result<(), IpcError> {
    let (program, args) = template.split_first().ok_or_else(|| IpcError {
        code: "synctex.editor_unset",
        detail: String::new(),
    })?;
    let args: Vec<String> = args
        .iter()
        .map(|a| fill(a, &loc.file, loc.line, loc.column))
        .collect();
    let mut child = std::process::Command::new(program)
        .args(args)
        .spawn()
        .map_err(|e| IpcError {
            code: "synctex.editor_failed",
            detail: e.to_string(),
        })?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// REQ-NFR-120: the companion file is read only for an authorized PDF. It is derived from that PDF.
pub(crate) fn read_synctex<R: Runtime>(
    app: &AppHandle<R>,
    pdf: &Path,
) -> Result<Vec<u8>, IpcError> {
    require_authorized(app, pdf)?;
    read_companion(pdf)
}

fn read_companion(pdf: &Path) -> Result<Vec<u8>, IpcError> {
    let file = synctex_file(pdf).ok_or_else(|| IpcError {
        code: "synctex.missing",
        detail: pdf
            .with_extension("synctex.gz")
            .to_string_lossy()
            .into_owned(),
    })?;
    Ok(FsSource.read_all(&file)?)
}

fn pdf_dir(pdf: &Path) -> &Path {
    pdf.parent().unwrap_or(Path::new("."))
}

fn doc_path(app: &AppHandle, doc: u64) -> Result<PathBuf, IpcError> {
    let state = app.state::<App>();
    let docs = state.docs.lock().unwrap();
    Ok(docs
        .get(&DocId(doc))
        .ok_or(DomainError::UnknownDoc)?
        .path
        .clone())
}

fn ensure_open(app: &AppHandle, pdf: &Path) -> Result<DocId, IpcError> {
    let find = || {
        app.state::<App>()
            .docs
            .lock()
            .unwrap()
            .iter()
            .find(|(_, d)| d.path == pdf)
            .map(|(id, _)| *id)
    };
    if let Some(id) = find() {
        return Ok(id);
    }
    open_path(app, pdf.to_path_buf())?;
    Ok(find().ok_or(DomainError::UnknownDoc)?)
}

pub(crate) fn require_source_access<R: Runtime>(
    app: &AppHandle<R>,
    pdf: &Path,
    source: &Path,
) -> Result<(), IpcError> {
    let beside_pdf =
        existing_file(pdf).is_some_and(|p| p.parent().is_some_and(|dir| source.starts_with(dir)));
    if beside_pdf {
        Ok(())
    } else {
        require_authorized(app, source)
    }
}

pub fn forward(app: &AppHandle, req: ForwardRequest) -> Result<(), IpcError> {
    let id = ensure_open(app, &req.pdf)?;
    let data = read_synctex(app, &req.pdf)?;
    let tex = std::path::absolute(&req.tex).map_err(|e| IpcError {
        code: DomainError::FileUnreadable(String::new()).code(),
        detail: e.to_string(),
    })?;
    require_source_access(app, &req.pdf, &tex)?;
    let target = SyncTexParser
        .forward(&data, pdf_dir(&req.pdf), &tex, req.line)?
        .ok_or_else(|| IpcError {
            code: "synctex.no_position",
            detail: format!("{}:{}", req.tex.display(), req.line),
        })?;
    app.emit_to(
        owner_of(app, id),
        "synctex:target",
        serde_json::json!({ "doc": id.0, "page": target.page, "rect": target.rect }),
    )
    .map_err(|e| IpcError {
        code: "synctex.emit_failed",
        detail: e.to_string(),
    })
}

/// Forward search from the command line or a second instance. Failures go to the WebView as `synctex:error`.
pub fn forward_or_notify(app: &AppHandle, req: ForwardRequest) {
    if let Err(err) = forward(app, req) {
        let _ = app.emit("synctex:error", err);
    }
}

pub fn inverse(app: &AppHandle, doc: u64, page: u32, x: f32, y: f32) -> Result<(), IpcError> {
    let pdf = doc_path(app, doc)?;
    let data = read_synctex(app, &pdf)?;
    let loc = SyncTexParser
        .inverse(&data, pdf_dir(&pdf), page, x, y)?
        .ok_or_else(|| IpcError {
            code: "synctex.no_position",
            detail: format!("page {page}"),
        })?;
    let file = existing_file(&loc.file).ok_or_else(|| IpcError {
        code: "synctex.source_missing",
        detail: loc.file.to_string_lossy().into_owned(),
    })?;
    require_source_access(app, &pdf, &file)?;
    let editor = app
        .state::<App>()
        .settings
        .lock()
        .unwrap()
        .synctex_editor
        .clone();
    run_editor(&editor, &SourceLocation { file, ..loc })
}

#[tauri::command]
pub fn synctex_editor_get(app: AppHandle) -> Vec<String> {
    app.state::<App>()
        .settings
        .lock()
        .unwrap()
        .synctex_editor
        .clone()
}

fn needs_confirmation(stored: &[String], editor: &[String]) -> bool {
    !editor.is_empty() && editor != stored
}

/// Debug quoting escapes newlines and control characters, so no argument can hide in the dialog.
fn command_line(editor: &[String]) -> String {
    editor
        .iter()
        .map(|a| format!("{a:?}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The WebView picks only the locale. The dialog text and the command line come from the core.
#[tauri::command]
pub async fn synctex_editor_set(
    app: AppHandle,
    editor: Vec<String>,
    locale: String,
) -> Result<(), IpcError> {
    if editor
        .first()
        .is_some_and(|program| program.trim().is_empty())
    {
        return Err(IpcError {
            code: "synctex.editor_unset",
            detail: String::new(),
        });
    }
    let stored = synctex_editor_get(app.clone());
    if needs_confirmation(&stored, &editor) {
        let text = crate::menu::labels(&locale);
        let label = |k: &str| text.get(k).cloned().unwrap_or_else(|| k.to_owned());
        let message = format!(
            "{}\n\n{}",
            label("synctex.confirmEditor"),
            command_line(&editor)
        );
        let buttons = MessageDialogButtons::OkCancelCustom(
            label("settings.synctexSave"),
            label("unsaved.cancel"),
        );
        let confirmed = crate::on_dialog(&app, move |a| {
            a.dialog().message(message).buttons(buttons).blocking_show()
        })
        .await?;
        if !confirmed {
            return Err(IpcError {
                code: "synctex.editor_declined",
                detail: String::new(),
            });
        }
    }
    let state = app.state::<App>();
    let mut s = state.settings.lock().unwrap();
    s.synctex_editor = editor;
    Ok(state.store.save(&s)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use annowltate_domain::SourceFiles;
    use annowltate_watch::FsSource;

    fn scratch_dir(name: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("annowltate-synctex-{name}-"))
            .tempdir()
            .unwrap()
    }

    /// REQ-SYN-110
    #[test]
    fn missing_synctex_file_is_named_in_the_error() {
        let scratch = scratch_dir("missing");
        let dir = scratch.path();
        let pdf = dir.join("main.pdf");
        annowltate_watch::atomic_write(&pdf, b"%PDF-1.4").unwrap();
        let err = read_companion(&pdf).err().unwrap();
        assert_eq!(err.code, "synctex.missing");
        assert_eq!(err.detail, dir.join("main.synctex.gz").to_string_lossy());
    }

    /// REQ-SYN-120
    #[test]
    fn synctex_is_read_again_after_the_pdf_is_replaced() {
        let scratch = scratch_dir("reload");
        let dir = scratch.path();
        let pdf = dir.join("main.pdf");
        let synctex = dir.join("main.synctex");
        annowltate_watch::atomic_write(&pdf, b"%PDF-1.4").unwrap();
        annowltate_watch::atomic_write(&synctex, b"first").unwrap();
        assert_eq!(read_companion(&pdf).ok().unwrap(), b"first");
        annowltate_watch::atomic_write(&synctex, b"second").unwrap();
        assert_eq!(read_companion(&pdf).ok().unwrap(), b"second");
        annowltate_watch::remove_file(&synctex).unwrap();
        assert_eq!(read_companion(&pdf).err().unwrap().code, "synctex.missing");
    }

    /// REQ-SYN-10, REQ-SYN-40
    #[test]
    fn forward_argument_with_and_without_column() {
        assert_eq!(
            parse_spec("main.tex:12:3"),
            Some((PathBuf::from("main.tex"), 12))
        );
        assert_eq!(
            parse_spec("main.tex:12"),
            Some((PathBuf::from("main.tex"), 12))
        );
        assert_eq!(
            parse_spec("/a/b.tex:7:0"),
            Some((PathBuf::from("/a/b.tex"), 7))
        );
        assert_eq!(
            parse_spec("C:\\doc\\main.tex:5"),
            Some((PathBuf::from("C:\\doc\\main.tex"), 5))
        );
        assert_eq!(parse_spec("main.tex:x"), None);
        assert_eq!(parse_spec("main.tex"), None);
    }

    /// REQ-SYN-10, REQ-SYN-20
    #[test]
    fn forward_request_needs_the_flag_and_both_values() {
        let argv: Vec<String> = ["app", "--synctex-forward", "main.tex:3:0", "/p/main.pdf"]
            .map(String::from)
            .to_vec();
        let req = forward_request(&argv).unwrap();
        assert_eq!(
            (req.tex, req.line, req.pdf),
            (PathBuf::from("main.tex"), 3, PathBuf::from("/p/main.pdf"))
        );
        assert!(forward_request(&["app".into(), "/p/main.pdf".into()]).is_none());
        assert!(forward_request(&[
            "app".into(),
            "--synctex-forward".into(),
            "main.tex:3".into()
        ])
        .is_none());
    }

    /// REQ-SYN-60
    #[test]
    fn editor_placeholders_are_replaced() {
        let loc = SourceLocation {
            file: PathBuf::from("/w/main.tex"),
            line: 12,
            column: 0,
        };
        let args = ["--goto", "%f:%l:%c", "--line=%l"];
        let out: Vec<String> = args
            .iter()
            .map(|a| fill(a, &loc.file, loc.line, loc.column))
            .collect();
        assert_eq!(out, ["--goto", "/w/main.tex:12:0", "--line=12"]);
    }

    /// REQ-SYN-80
    #[test]
    fn file_name_with_shell_characters_stays_one_argument() {
        let file = PathBuf::from("/w/a $(touch x) %l; rm -rf.tex");
        assert_eq!(fill("%f", &file, 1, 0), "/w/a $(touch x) %l; rm -rf.tex");
        assert_eq!(fill("a%%f", &file, 1, 0), format!("a%{}", file.display()));
    }

    /// REQ-SYN-80
    #[test]
    fn only_a_new_editor_command_needs_confirmation() {
        let code: Vec<String> = ["code", "--goto", "%f:%l:%c"].map(String::from).to_vec();
        let vim: Vec<String> = ["vim", "+%l", "%f"].map(String::from).to_vec();
        assert!(needs_confirmation(&[], &code));
        assert!(needs_confirmation(&code, &vim));
        assert!(!needs_confirmation(&code, &code));
        assert!(!needs_confirmation(&code, &[]));
    }

    /// REQ-SYN-80
    #[test]
    fn command_line_shows_every_argument_escaped() {
        let editor = ["sh", "-c", "a b\nrm -rf ~", "\u{202e}x"].map(String::from);
        assert_eq!(
            command_line(&editor),
            r#""sh" "-c" "a b\nrm -rf ~" "\u{202e}x""#
        );
    }

    /// REQ-SYN-80
    #[test]
    fn missing_editor_is_reported_without_starting_anything() {
        let loc = SourceLocation {
            file: PathBuf::from("/w/main.tex"),
            line: 1,
            column: 0,
        };
        assert_eq!(
            run_editor(&[], &loc).unwrap_err().code,
            "synctex.editor_unset"
        );
    }

    /// REQ-SYN-50
    #[cfg(unix)]
    #[test]
    fn inverse_hit_on_the_fixture_runs_the_editor_with_file_and_line() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/synctex");
        let data = FsSource
            .read_all(&fixtures.join("main.synctex.gz"))
            .unwrap();
        let at = SyncTexParser
            .forward(&data, &fixtures, Path::new("main.tex"), 3)
            .unwrap()
            .unwrap();
        let [x, y, _, h] = at.rect;
        let loc = SyncTexParser
            .inverse(&data, &fixtures, at.page, x + 1.0, y + h / 2.0)
            .unwrap()
            .unwrap();
        let file = existing_file(&loc.file).unwrap();
        let scratch = scratch_dir("inverse");
        let out = scratch.path().join("args.txt");
        let template = [
            "sh".to_owned(),
            "-c".to_owned(),
            format!("echo \"$0 $1\" > {}", out.display()),
            "%f".to_owned(),
            "%l".to_owned(),
        ];
        let started = run_editor(
            &template,
            &SourceLocation {
                file: file.clone(),
                ..loc
            },
        );
        assert!(started.is_ok());
        for _ in 0..100 {
            if FsSource.read_all(&out).is_ok_and(|b| !b.is_empty()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let written = String::from_utf8(FsSource.read_all(&out).unwrap()).unwrap();
        assert_eq!(written.trim(), format!("{} 3", file.display()));
    }
}
