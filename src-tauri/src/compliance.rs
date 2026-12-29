use crate::auth::save_and_open;
use crate::dialogs::{on_dialog, pdf_dialog};
use crate::docs::commit;
use crate::state::{run_blocking, App, IpcError};
use crate::windows::doc_target;
use annowltate_domain::{Bitmap, DocId, DomainError, PdfEngine, PdfaBlocker};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub(crate) fn require_signature_confirmation(
    bytes: &[u8],
    confirmed: bool,
) -> Result<(), IpcError> {
    if !confirmed && annowltate_pdf::has_digital_signature(bytes)? {
        return Err(IpcError {
            code: "signature.rewrite",
            detail: String::new(),
        });
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct RedactPage {
    page: u32,
    rects: Vec<[f32; 4]>,
}

#[derive(Serialize)]
pub struct RedactReport {
    raster_pages: Vec<u32>,
}

fn redact_pages(
    before: &[u8],
    pages: &[RedactPage],
    fill: [u8; 3],
    render: impl Fn(u32, f32) -> Result<Bitmap, DomainError>,
) -> Result<(Vec<u8>, Vec<u32>), DomainError> {
    let mut bytes = before.to_vec();
    let mut raster_pages = Vec::new();
    for RedactPage { page, rects } in pages {
        let exact = annowltate_pdf::remove_under_marks(&bytes, *page, rects, fill);
        let (next, raster) = redact_page(&bytes, *page, rects, fill, exact, |scale| {
            render(*page, scale)
        })?;
        bytes = next;
        raster_pages.extend(raster);
    }
    Ok((bytes, raster_pages))
}

fn redact_page(
    before: &[u8],
    page: u32,
    rects: &[[f32; 4]],
    fill: [u8; 3],
    exact: Result<Option<Vec<u8>>, DomainError>,
    render: impl FnOnce(f32) -> Result<Bitmap, DomainError>,
) -> Result<(Vec<u8>, Option<u32>), DomainError> {
    if let Ok(Some(bytes)) = exact {
        return Ok((bytes, None));
    }
    const SCALE: f32 = 2.0;
    let mut bmp = render(SCALE)?;
    annowltate_pdf::burn(&mut bmp.rgba, bmp.width, bmp.height, SCALE, rects, fill);
    let bytes =
        annowltate_pdf::flatten_page(before, page, &bmp.rgba, bmp.width, bmp.height, SCALE)?;
    Ok((bytes, Some(page)))
}

#[tauri::command]
pub async fn doc_redact(
    app: AppHandle,
    doc: u64,
    pages: Vec<RedactPage>,
    sanitize: bool,
    confirmed: bool,
    fill: [u8; 3],
) -> Result<RedactReport, IpcError> {
    run_blocking(move || {
        let id = DocId(doc);
        let state = app.state::<App>();
        let before = state.engine.save(id)?;
        require_signature_confirmation(&before, confirmed)?;
        let (bytes, raster_pages) = redact_pages(&before, &pages, fill, |page, scale| {
            state.engine.render(id, page, scale)
        })?;
        let bytes = if sanitize {
            annowltate_pdf::sanitize(&bytes)?
        } else {
            bytes
        };
        commit(&app, id, before, bytes);
        state.registry().full_rewrite.insert(id);
        Ok(RedactReport { raster_pages })
    })
    .await
}

#[tauri::command]
pub async fn doc_metadata(app: AppHandle, doc: u64) -> Result<[String; 8], IpcError> {
    run_blocking(move || {
        let bytes = app.state::<App>().engine.bytes_arc(DocId(doc))?;
        Ok(annowltate_pdf::metadata_all(&bytes)?)
    })
    .await
}

#[tauri::command]
pub async fn doc_xmp(app: AppHandle, doc: u64) -> Result<String, IpcError> {
    run_blocking(move || {
        let bytes = app.state::<App>().engine.bytes_arc(DocId(doc))?;
        Ok(annowltate_pdf::xmp_packet(&bytes)?)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocProperties {
    version: String,
    pages: usize,
    first_page_size: Option<[f64; 2]>,
    file_size: usize,
    encrypted: bool,
    tagged: bool,
    pdfa: String,
    conflicts: Vec<PropConflict>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PropConflict {
    field: &'static str,
    info: String,
    xmp: String,
}

#[tauri::command]
pub async fn doc_properties(app: AppHandle, doc: u64) -> Result<DocProperties, IpcError> {
    run_blocking(move || {
        let bytes = app.state::<App>().engine.bytes_arc(DocId(doc))?;
        let p = annowltate_pdf::properties(&bytes)?;
        Ok(DocProperties {
            version: p.version,
            pages: p.pages,
            first_page_size: p.first_page_size,
            file_size: p.file_size,
            encrypted: p.encrypted,
            tagged: p.tagged,
            pdfa: p.pdfa,
            conflicts: p
                .conflicts
                .into_iter()
                .map(|c| PropConflict {
                    field: c.field,
                    info: c.info,
                    xmp: c.xmp,
                })
                .collect(),
        })
    })
    .await
}

#[tauri::command]
pub async fn doc_signed(app: AppHandle, doc: u64) -> Result<bool, IpcError> {
    run_blocking(move || {
        let bytes = app.state::<App>().engine.bytes_arc(DocId(doc))?;
        Ok(annowltate_pdf::has_digital_signature(&bytes)?)
    })
    .await
}

#[tauri::command]
pub fn doc_set_metadata(app: AppHandle, doc: u64, values: [String; 4]) -> Result<(), IpcError> {
    crate::docs::edit_bytes(&app, doc, |b| annowltate_pdf::set_metadata(b, &values))
}

#[derive(Serialize)]
pub struct PdfaReport {
    blockers: Vec<PdfaBlocker>,
    ghostscript: bool,
}

#[tauri::command]
pub async fn doc_pdfa_check(
    app: AppHandle,
    doc: u64,
    unicode: bool,
) -> Result<PdfaReport, IpcError> {
    run_blocking(move || {
        let bytes = app.state::<App>().engine.bytes_arc(DocId(doc))?;
        Ok(PdfaReport {
            blockers: annowltate_pdf::pdfa_check(&bytes, unicode)?,
            ghostscript: annowltate_watch::ghostscript().is_some(),
        })
    })
    .await
}

/// REQ-PDA-70: the Ghostscript result must pass the built-in check before it is offered.
fn pdfa_ghostscript(bytes: &[u8]) -> Result<(Vec<u8>, Vec<String>), IpcError> {
    let failed = |detail: String| IpcError {
        code: "pdfa.converter",
        detail,
    };
    let gs = annowltate_watch::ghostscript().ok_or_else(|| failed("not installed".into()))?;
    let out = annowltate_watch::ghostscript_pdfa(&gs, bytes, &annowltate_pdf::srgb_icc())
        .map_err(|e| failed(e.to_string()))?;
    let left = annowltate_pdf::pdfa_check(&out, false)?;
    if !left.is_empty() || !annowltate_pdf::claims_pdfa(&out) {
        let codes: Vec<String> = left.into_iter().map(|b| b.code).collect();
        return Err(DomainError::PdfaBlocked(codes.join(",")).into());
    }
    Ok((out, vec!["ghostscript".into()]))
}

/// REQ-PDA-60: the result goes to a new file; the source file stays unchanged.
#[tauri::command]
pub async fn doc_pdfa_convert(
    app: AppHandle,
    doc: u64,
    ghostscript: bool,
    unicode: bool,
    confirmed: bool,
) -> Result<Option<Vec<String>>, IpcError> {
    if ghostscript && unicode {
        return Err(IpcError {
            code: "pdfa.converter",
            detail: "PDF/A-2u needs the built-in converter".into(),
        });
    }
    let id = DocId(doc);
    let worker = app.clone();
    let (out, removed) = run_blocking(move || {
        let bytes = worker.state::<App>().engine.save(id)?;
        require_signature_confirmation(&bytes, confirmed)?;
        if ghostscript {
            pdfa_ghostscript(&bytes)
        } else {
            Ok(annowltate_pdf::pdfa_convert(&bytes, unicode)?)
        }
    })
    .await?;
    let state = app.state::<App>();
    let source = state.doc_path(id).unwrap_or_default();
    let stem = state.doc_stem(id).unwrap_or_default();
    let name = format!("{stem}-pdfa.pdf");
    let picked = on_dialog(&app, move |a| {
        pdf_dialog(&a).set_file_name(name).blocking_save_file()
    })
    .await?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    if path == source {
        return Err(IpcError {
            code: "pdfa.same_file",
            detail: String::new(),
        });
    }
    run_blocking(move || {
        let target = doc_target(&app, id);
        save_and_open(&app, path, &out, &target)?;
        Ok(Some(removed))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: [u8; 3] = [0, 0, 0];

    fn white(scale: f32) -> Result<Bitmap, DomainError> {
        let (width, height) = ((612.0 * scale) as u32, (792.0 * scale) as u32);
        Ok(Bitmap {
            width,
            height,
            rgba: vec![255; (width * height * 4) as usize],
        })
    }

    /// REQ-PGE-310: a failed exact removal falls back to raster instead of aborting the redaction.
    #[test]
    fn failed_exact_removal_falls_back_to_raster() {
        let src = include_bytes!("../../fixtures/multipage.pdf");
        let failed = Err(DomainError::PdfInvalid("walker".into()));
        let (bytes, raster) =
            redact_page(src, 0, &[[10.0, 10.0, 50.0, 50.0]], BLACK, failed, white).unwrap();
        assert_eq!(raster, Some(0));
        assert_eq!(
            annowltate_pdf::page_count(&bytes).unwrap(),
            annowltate_pdf::page_count(src).unwrap()
        );
        let exact =
            redact_page(src, 0, &[[0.0; 4]], BLACK, Ok(Some(b"x".to_vec())), white).unwrap();
        assert_eq!(exact, (b"x".to_vec(), None));
    }

    /// REQ-PGE-310: an unreadable document aborts the redaction and writes nothing.
    #[test]
    fn unreadable_document_aborts_redaction() {
        let failed = Err(DomainError::PdfInvalid("load".into()));
        assert!(redact_page(b"not a pdf", 0, &[[0.0; 4]], BLACK, failed, white).is_err());
    }

    /// REQ-PGE-240: one call redacts every marked page and keeps the page count.
    #[test]
    fn all_marked_pages_are_redacted_in_one_pass() {
        let src = include_bytes!("../../fixtures/multipage.pdf");
        let pages = [
            RedactPage {
                page: 0,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
            RedactPage {
                page: 1,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
        ];
        let (bytes, _) = redact_pages(src, &pages, BLACK, |_, scale| white(scale)).unwrap();
        assert_ne!(bytes, src.to_vec());
        assert_eq!(
            annowltate_pdf::page_count(&bytes).unwrap(),
            annowltate_pdf::page_count(src).unwrap()
        );
    }

    /// REQ-PGE-240: a page that cannot be redacted fails the whole call, so no page is written.
    #[test]
    fn missing_page_fails_the_whole_redaction() {
        let src = include_bytes!("../../fixtures/multipage.pdf");
        let pages = [
            RedactPage {
                page: 0,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
            RedactPage {
                page: 999,
                rects: vec![[10.0, 10.0, 50.0, 50.0]],
            },
        ];
        assert!(redact_pages(src, &pages, BLACK, |_, scale| white(scale)).is_err());
    }
}
