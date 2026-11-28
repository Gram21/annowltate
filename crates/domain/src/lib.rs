use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("file.unreadable")]
    FileUnreadable(String),
    #[error("pdf.invalid")]
    PdfInvalid(String),
    #[error("pdf.password_required")]
    PasswordRequired,
    #[error("doc.unknown")]
    UnknownDoc,
    #[error("page.out_of_range")]
    PageOutOfRange,
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::FileUnreadable(_) => "file.unreadable",
            Self::PdfInvalid(_) => "pdf.invalid",
            Self::PasswordRequired => "pdf.password_required",
            Self::UnknownDoc => "doc.unknown",
            Self::PageOutOfRange => "page.out_of_range",
        }
    }
}

pub type Result<T> = std::result::Result<T, DomainError>;

/// Random token. The WebView never sees file paths, only this id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DocId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocInfo {
    pub id: DocId,
    pub rev: u32,
    pub title: String,
    pub pages: Vec<PageSize>,
}

pub const TILE_SIZE: u32 = 512;

/// Raw RGBA bitmap, row-major, top-down.
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A link on a page. `x`, `y` are in PDF points from the top-left corner of the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub target: LinkTarget,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LinkTarget {
    Page { page: u32 },
    Uri { uri: String },
}

/// A search match. Rects are in PDF points from the top-left corner of the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    pub page: u32,
    pub rects: Vec<[f32; 4]>,
}

pub const SEARCH_MAX_HITS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutlineItem {
    pub title: String,
    pub page: Option<u32>,
    pub children: Vec<OutlineItem>,
}

/// Port: parse and render PDF documents. Implemented in `annowltate-pdf`.
pub trait PdfEngine: Send + Sync {
    fn open(&self, id: DocId, rev: u32, name: &str, bytes: Arc<[u8]>) -> Result<DocInfo>;
    fn render(&self, id: DocId, page: u32, scale: f32) -> Result<Bitmap>;
    /// Render tile `(x, y)` of the page at `scale`. Tiles are `TILE_SIZE` px squares; edge tiles are smaller.
    fn render_tile(&self, id: DocId, page: u32, scale: f32, x: u32, y: u32) -> Result<Bitmap>;
    /// Links of one page. Only page jumps and http, https or mailto URIs are returned.
    fn links(&self, id: DocId, page: u32) -> Result<Vec<Link>>;
    /// Document outline as a tree. Empty if the document has none.
    fn outline(&self, id: DocId) -> Result<Vec<OutlineItem>>;
    /// All matches in page order, capped at `SEARCH_MAX_HITS`. Rects are `[x, y, width, height]`.
    fn search(&self, id: DocId, query: &str, match_case: bool) -> Result<Vec<SearchHit>>;
    fn close(&self, id: DocId);
}

/// Port: access to source files. Implemented in `annowltate-watch`.
pub trait SourceFiles: Send + Sync {
    /// Read the whole file and close it. No handle stays open.
    fn read_all(&self, path: &std::path::Path) -> Result<Vec<u8>>;
}
