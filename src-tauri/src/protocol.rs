use crate::state::{App, ZOOM_MAX, ZOOM_MIN};
use annowltate_domain::{DocId, DomainError};
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Manager};

#[derive(Debug, PartialEq)]
struct TileRequest {
    doc: u64,
    rev: u32,
    page: u32,
    scale: f32,
    tile: Option<(u32, u32)>,
    annotations: bool,
}

fn parse_annotations<'a>(mut parts: impl Iterator<Item = &'a str>) -> Result<bool, StatusCode> {
    match (parts.next(), parts.next()) {
        (None, None) => Ok(true),
        (Some("plain"), None) => Ok(false),
        _ => Err(StatusCode::NOT_FOUND),
    }
}

fn parse_tile_path(path: &str) -> Result<TileRequest, StatusCode> {
    let mut parts = path.trim_start_matches('/').split('/');
    let kind = parts.next();
    let is_tile = match kind {
        Some("tile") => true,
        Some("page") => false,
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let doc = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let rev = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let page = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let scale = parts.next().ok_or(StatusCode::NOT_FOUND)?;
    let tile = if is_tile {
        let x = parts.next().ok_or(StatusCode::NOT_FOUND)?;
        let y = parts.next().ok_or(StatusCode::NOT_FOUND)?;
        let x: u32 = x.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
        let y: u32 = y.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
        Some((x, y))
    } else {
        None
    };
    let annotations = parse_annotations(parts)?;
    let doc: u64 = doc.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let rev: u32 = rev.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let page: u32 = page.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let scale: f32 = scale.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    if !(ZOOM_MIN..=ZOOM_MAX).contains(&scale) {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(TileRequest {
        doc,
        rev,
        page,
        scale,
        tile,
        annotations,
    })
}

/// `owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}` or `/page/{doc}/{rev}/{page}/{scale}`:
/// body is u32 LE width, u32 LE height, then RGBA.
fn tile(app: &AppHandle, path: &str) -> Result<Vec<u8>, StatusCode> {
    let req = parse_tile_path(path)?;
    let state = app.state::<App>();
    match state.registry().docs.get(&DocId(req.doc)) {
        Some(e) if e.rev == req.rev => {}
        _ => return Err(StatusCode::GONE),
    }
    let map_err = |e: DomainError| match e {
        DomainError::PageOutOfRange => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    match req.tile {
        Some((x, y)) => state
            .engine
            .render_tile_frame(DocId(req.doc), req.page, req.scale, x, y, req.annotations)
            .map_err(map_err),
        None => state
            .engine
            .render_page_frame(DocId(req.doc), req.page, req.scale, req.annotations)
            .map_err(map_err),
    }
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
                .header("cache-control", "public, max-age=31536000, immutable")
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
                tile: Some((4, 5)),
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
                tile: Some((4, 5)),
                annotations: false,
            })
        );
        assert_eq!(
            parse_tile_path("/page/1/2/3/2.0"),
            Ok(TileRequest {
                doc: 1,
                rev: 2,
                page: 3,
                scale: 2.0,
                tile: None,
                annotations: true,
            })
        );
        assert_eq!(
            parse_tile_path("/page/1/2/3/2.0/plain"),
            Ok(TileRequest {
                doc: 1,
                rev: 2,
                page: 3,
                scale: 2.0,
                tile: None,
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
            parse_tile_path("/page/1/2/3/1.5/other"),
            Err(StatusCode::NOT_FOUND)
        );
        assert_eq!(
            parse_tile_path("/tile/1/2/3/99.0/4/5"),
            Err(StatusCode::BAD_REQUEST)
        );
    }
}
