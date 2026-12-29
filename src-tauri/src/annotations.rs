use crate::docs::{edit_bytes, edit_bytes_opt, edit_doc};
use crate::state::{
    run_blocking, App, IpcError, OPACITY_MAX, OPACITY_MIN, SIGNATURE_MAX_B64, STROKE_MAX,
    STROKE_MIN,
};
use annowltate_domain::{
    DocId, DomainError, Link, MarkupKind, OutlineItem, PdfEngine, SearchHit, TextSpan, TextUnit,
    TextWord,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn doc_links(app: AppHandle, doc: u64, page: u32) -> Result<Vec<Link>, IpcError> {
    run_blocking(move || Ok(app.state::<App>().engine.links(DocId(doc), page)?)).await
}

#[tauri::command]
pub async fn doc_outline(app: AppHandle, doc: u64) -> Result<Vec<OutlineItem>, IpcError> {
    run_blocking(move || Ok(app.state::<App>().engine.outline(DocId(doc))?)).await
}

#[tauri::command]
pub async fn doc_search(
    app: AppHandle,
    doc: u64,
    query: String,
    match_case: bool,
) -> Result<Vec<SearchHit>, IpcError> {
    run_blocking(move || {
        Ok(app
            .state::<App>()
            .engine
            .search(DocId(doc), &query, match_case)?)
    })
    .await
}

#[tauri::command]
pub async fn doc_char_at(
    app: AppHandle,
    doc: u64,
    page: u32,
    point: [f32; 2],
) -> Result<Option<u32>, IpcError> {
    run_blocking(move || Ok(app.state::<App>().engine.char_at(DocId(doc), page, point)?)).await
}

#[tauri::command]
pub async fn doc_text_span(
    app: AppHandle,
    doc: u64,
    page: u32,
    start: u32,
    end: u32,
) -> Result<TextSpan, IpcError> {
    run_blocking(move || {
        Ok(app
            .state::<App>()
            .engine
            .text_span(DocId(doc), page, start, end)?)
    })
    .await
}

/// REQ-VIW-285: words of a page, to fit the link preview to the destination's entry.
#[tauri::command]
pub async fn doc_text_words(
    app: AppHandle,
    doc: u64,
    page: u32,
) -> Result<Vec<TextWord>, IpcError> {
    run_blocking(move || Ok(app.state::<App>().engine.text_words(DocId(doc), page)?)).await
}

#[tauri::command]
pub async fn doc_unit_bounds(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
    unit: TextUnit,
) -> Result<Option<[u32; 2]>, IpcError> {
    run_blocking(move || {
        Ok(app
            .state::<App>()
            .engine
            .unit_bounds(DocId(doc), page, index, unit)?)
    })
    .await
}

#[tauri::command]
pub async fn doc_text_rects(
    app: AppHandle,
    doc: u64,
    page: u32,
    region: [f32; 4],
) -> Result<Vec<[f32; 4]>, IpcError> {
    run_blocking(move || {
        Ok(app
            .state::<App>()
            .engine
            .snap_text(DocId(doc), page, region)?)
    })
    .await
}

fn markup_rects(
    app: &AppHandle,
    id: DocId,
    page: u32,
    kind: MarkupKind,
    rects: &[[f32; 4]],
    rgb: [u8; 3],
) -> Result<(), IpcError> {
    let author = app.state::<App>().author();
    edit_doc(app, id.0, |engine| {
        engine.add_markup(id, page, kind, rects, rgb, &author)?;
        Ok(true)
    })
}

#[tauri::command]
pub fn doc_markup(
    app: AppHandle,
    doc: u64,
    page: u32,
    kind: MarkupKind,
    region: [f32; 4],
    rgb: [u8; 3],
) -> Result<(), IpcError> {
    let rects = app
        .state::<App>()
        .engine
        .snap_text(DocId(doc), page, region)?;
    if rects.is_empty() {
        return Ok(());
    }
    markup_rects(&app, DocId(doc), page, kind, &rects, rgb)
}

#[tauri::command]
pub fn doc_markup_rects(
    app: AppHandle,
    doc: u64,
    page: u32,
    kind: MarkupKind,
    rects: Vec<[f32; 4]>,
    rgb: [u8; 3],
) -> Result<(), IpcError> {
    if rects.is_empty() {
        return Ok(());
    }
    markup_rects(&app, DocId(doc), page, kind, &rects, rgb)
}

#[derive(Deserialize)]
pub struct AnnotationSpec {
    kind: String,
    rect: [f32; 4],
    points: Vec<[f32; 2]>,
    text: String,
    rgb: [u8; 3],
    width: f32,
    opacity: f32,
}

#[tauri::command]
pub fn doc_annotate(
    app: AppHandle,
    doc: u64,
    page: u32,
    spec: AnnotationSpec,
) -> Result<(), IpcError> {
    let AnnotationSpec {
        kind,
        rect,
        points,
        text,
        rgb,
        width,
        opacity,
    } = spec;
    let shape = match kind.as_str() {
        "rect" => annowltate_pdf::Shape::Rect,
        "ellipse" => annowltate_pdf::Shape::Ellipse,
        "ink" => annowltate_pdf::Shape::Ink(points),
        "line" | "arrow" => match points[..] {
            [a, b] => annowltate_pdf::Shape::Line([a, b], kind == "arrow"),
            _ => {
                return Err(IpcError {
                    code: "annotation.kind",
                    detail: kind,
                })
            }
        },
        "note" => annowltate_pdf::Shape::Note(text),
        "freetext" => annowltate_pdf::Shape::FreeText(text),
        _ => {
            return Err(IpcError {
                code: "annotation.kind",
                detail: kind,
            })
        }
    };
    let author = app.state::<App>().author();
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::add_annotation(
            b,
            page,
            &shape,
            rect,
            rgb,
            width.clamp(STROKE_MIN, STROKE_MAX),
            opacity.clamp(OPACITY_MIN, OPACITY_MAX),
            &author,
        )
    })
}

fn signatures_edit(
    app: &AppHandle,
    f: impl FnOnce(&mut Vec<String>),
) -> Result<Vec<String>, IpcError> {
    Ok(app.state::<App>().update_settings(|s| {
        f(&mut s.signatures);
        s.signatures.clone()
    })?)
}

#[tauri::command]
pub fn sig_list(app: AppHandle) -> Vec<String> {
    app.state::<App>().settings().signatures.clone()
}

fn decode_signature_png(png: &str) -> Result<Vec<u8>, DomainError> {
    use base64::Engine;
    if png.len() > SIGNATURE_MAX_B64 {
        return Err(DomainError::PdfInvalid("signature image".into()));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png)
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err(DomainError::PdfInvalid("signature image".into()));
    }
    Ok(bytes)
}

#[tauri::command]
pub fn sig_add(app: AppHandle, png: String) -> Result<Vec<String>, IpcError> {
    decode_signature_png(&png)?;
    signatures_edit(&app, |l| l.push(png))
}

#[tauri::command]
pub fn sig_remove(app: AppHandle, index: usize) -> Result<Vec<String>, IpcError> {
    signatures_edit(&app, |l| {
        if index < l.len() {
            l.remove(index);
        }
    })
}

#[tauri::command]
pub fn doc_place_signature(
    app: AppHandle,
    doc: u64,
    page: u32,
    rect: [f32; 4],
    index: usize,
) -> Result<(), IpcError> {
    use base64::Engine;
    let png = app
        .state::<App>()
        .settings()
        .signatures
        .get(index)
        .cloned()
        .ok_or_else(|| DomainError::PdfInvalid("signature".into()))?;
    let image = base64::engine::general_purpose::STANDARD
        .decode(png)
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::embed_image(b, page, rect, &image)
    })
}

#[derive(Serialize)]
pub struct AnnotationDto {
    page: u32,
    index: u32,
    kind: String,
    contents: String,
    author: String,
    editable: bool,
    rect: [f32; 4],
    color: Option<[u8; 3]>,
    covered: String,
}

#[tauri::command]
pub async fn doc_annotations(app: AppHandle, doc: u64) -> Result<Vec<AnnotationDto>, IpcError> {
    run_blocking(move || {
        let state = app.state::<App>();
        let bytes = state.engine.bytes_arc(DocId(doc))?;
        Ok(annowltate_pdf::list_annotations(&bytes)?
            .into_iter()
            .map(|a| {
                let covered = a
                    .covered
                    .and_then(|r| state.engine.text_in(DocId(doc), a.page, r).ok())
                    .unwrap_or_default();
                AnnotationDto {
                    page: a.page,
                    index: a.index,
                    kind: a.kind,
                    contents: a.contents,
                    author: a.author,
                    editable: a.editable,
                    rect: a.rect,
                    color: a.color,
                    covered,
                }
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub fn doc_annotation_delete(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::remove_annotation_index(b, page, index)
    })
}

#[tauri::command]
pub fn doc_annotation_contents(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
    contents: String,
) -> Result<(), IpcError> {
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::set_annotation_contents(b, page, index, &contents)
    })
}

#[tauri::command]
pub fn doc_annotation_reply(
    app: AppHandle,
    doc: u64,
    page: u32,
    index: u32,
    contents: String,
) -> Result<(), IpcError> {
    let author = app.state::<App>().author();
    edit_bytes(&app, doc, |b| {
        annowltate_pdf::reply_annotation(b, page, index, &contents, &author)
    })
}

#[tauri::command]
pub fn doc_annotation_move(
    app: AppHandle,
    doc: u64,
    page: u32,
    at: [f32; 2],
    by: [f32; 2],
) -> Result<(), IpcError> {
    edit_bytes_opt(&app, doc, |b| {
        annowltate_pdf::move_annotation_at(b, page, at[0], at[1], by[0], by[1])
    })
}

#[tauri::command]
pub fn doc_annotation_resize(
    app: AppHandle,
    doc: u64,
    page: u32,
    at: [f32; 2],
    by: [f32; 2],
) -> Result<(), IpcError> {
    edit_bytes_opt(&app, doc, |b| {
        annowltate_pdf::resize_annotation_at(b, page, at[0], at[1], by[0], by[1])
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn doc_annotation_style(
    app: AppHandle,
    doc: u64,
    page: u32,
    at: [f32; 2],
    rgb: Option<[u8; 3]>,
    fill: Option<[u8; 3]>,
    keep_fill: bool,
    width: f32,
    opacity: f32,
    font_size: Option<f32>,
    border: Option<[u8; 3]>,
    keep_border: bool,
) -> Result<(), IpcError> {
    edit_bytes_opt(&app, doc, |b| {
        annowltate_pdf::restyle_annotation_at(
            b,
            page,
            at[0],
            at[1],
            rgb,
            (!keep_fill).then_some(fill),
            width.clamp(STROKE_MIN, STROKE_MAX),
            opacity.clamp(OPACITY_MIN, OPACITY_MAX),
            font_size,
            (!keep_border).then_some(border),
        )
    })
}

#[tauri::command]
pub fn doc_annotation_remove(
    app: AppHandle,
    doc: u64,
    page: u32,
    x: f32,
    y: f32,
) -> Result<(), IpcError> {
    edit_bytes_opt(&app, doc, |b| {
        annowltate_pdf::remove_annotation_at(b, page, x, y)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_signature_is_rejected_before_base64_decoding() {
        let oversized = "!".repeat(SIGNATURE_MAX_B64 + 1);
        let err = decode_signature_png(&oversized).unwrap_err();
        assert_eq!(err, DomainError::PdfInvalid("signature image".into()));
    }
}
