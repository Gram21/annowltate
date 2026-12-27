use crate::state::{App, ZOOM_MAX, ZOOM_MIN};
use annowltate_domain::{DocId, DomainError, PdfEngine};
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Manager};

#[derive(Debug, PartialEq)]
struct TileRequest {
    doc: u64,
    rev: u32,
    page: u32,
    scale: f32,
    x: u32,
    y: u32,
    annotations: bool,
}

fn parse_tile_path(path: &str) -> Result<TileRequest, StatusCode> {
    let mut parts = path.trim_start_matches('/').split('/');
    if parts.next() != Some("tile") {
        return Err(StatusCode::NOT_FOUND);
    }
    let doc = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let rev = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let page = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let scale = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let x = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let y = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let annotations = match (parts.next(), parts.next()) {
        (None, None) => true,
        (Some("plain"), None) => false,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let doc: u64 = doc.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let rev: u32 = rev.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let page: u32 = page.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let scale: f32 = scale.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let x: u32 = x.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let y: u32 = y.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    if !(ZOOM_MIN..=ZOOM_MAX).contains(&scale) {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(TileRequest {
        doc,
        rev,
        page,
        scale,
        x,
        y,
        annotations,
    })
}

/// owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}: body is u32 LE width, u32 LE height, then RGBA.
fn tile(app: &AppHandle, path: &str) -> Result<Vec<u8>, StatusCode> {
    let req = parse_tile_path(path)?;
    let state = app.state::<App>();
    match state.registry().docs.get(&DocId(req.doc)) {
        Some(e) if e.rev == req.rev => {}
        _ => return Err(StatusCode::GONE),
    }
    let bmp = state
        .engine
        .render_tile_with(
            DocId(req.doc),
            req.page,
            req.scale,
            req.x,
            req.y,
            req.annotations,
        )
        .map_err(|e| match e {
            DomainError::PageOutOfRange => StatusCode::NOT_FOUND,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    let mut body = Vec::with_capacity(8 + bmp.rgba.len());
    body.extend_from_slice(&bmp.width.to_le_bytes());
    body.extend_from_slice(&bmp.height.to_le_bytes());
    body.extend_from_slice(&bmp.rgba);
    Ok(body)
}

pub(crate) fn handle_tile_request(
    app: AppHandle,
    path: String,
    responder: tauri::UriSchemeResponder,
) {
    tauri::async_runtime::spawn_blocking(move || {
        let resp = match tile(&app, &path) {
            Ok(body) => Response::builder()
                .header("content-type", "application/octet-stream")
                .header("access-control-allow-origin", "*")
                .body(body),
            Err(code) => Response::builder().status(code).body(Vec::new()),
        };
        let resp = resp.unwrap_or_else(|_| {
            let mut fallback = Response::new(Vec::new());
            *fallback.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
            fallback
        });
        responder.respond(resp);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_path_parses_annotated_and_plain_without_extra_segments() {
        assert_eq!(
            parse_tile_path("/tile/1/2/3/1.5/4/5"),
            Ok(TileRequest {
                doc: 1,
                rev: 2,
                page: 3,
                scale: 1.5,
                x: 4,
                y: 5,
                annotations: true,
            })
        );
        assert_eq!(
            parse_tile_path("/tile/1/2/3/1.5/4/5/plain"),
            Ok(TileRequest {
                doc: 1,
                rev: 2,
                page: 3,
                scale: 1.5,
                x: 4,
                y: 5,
                annotations: false,
            })
        );
        assert_eq!(
            parse_tile_path("/tile/1/2/3/1.5/4/5/other"),
            Err(StatusCode::NOT_FOUND)
        );
        assert_eq!(
            parse_tile_path("/tile/1/2/3/1.5/4/5/plain/extra"),
            Err(StatusCode::NOT_FOUND)
        );
        assert_eq!(
            parse_tile_path("/tile/1/2/3/99.0/4/5"),
            Err(StatusCode::BAD_REQUEST)
        );
    }
}
