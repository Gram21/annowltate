use crate::geom::{top_left, Geometry};
use annowltate_domain::{DomainError, Result};
use pdfium_render::prelude::*;

pub(crate) fn page_of<'a>(doc: &PdfDocument<'a>, page: u32) -> Result<PdfPage<'a>> {
    let index = i32::try_from(page).map_err(|_| DomainError::PageOutOfRange)?;
    doc.pages()
        .get(index)
        .map_err(|_| DomainError::PageOutOfRange)
}

/// The displayed page as pdfium shows it: CropBox within MediaBox, turned by /Rotate.
pub(crate) fn page_geometry(page: &PdfPage) -> Result<Geometry> {
    let b = page
        .boundaries()
        .bounding()
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?
        .bounds;
    let rotate = page.rotation().map_or(0, |r| r.as_degrees() as i64);
    Ok(Geometry::new(
        [
            b.left().value,
            b.bottom().value,
            b.right().value,
            b.top().value,
        ],
        rotate,
    ))
}

/// A user-space rect as `[left, top, right, bottom]` from the top-left of the displayed page.
pub(crate) fn shown(g: &Geometry, r: PdfRect) -> [f32; 4] {
    let corners = [
        r.left().value,
        r.bottom().value,
        r.right().value,
        r.top().value,
    ];
    let [x, y, w, h] = top_left(g, &corners).unwrap_or_default();
    [x, y, x + w, y + h]
}
