use serde::{Deserialize, Serialize};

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
    /// `/PageLabels` text per page. Empty string where the page has no label.
    pub labels: Vec<String>,
    /// The AcroForm has an `/XFA` entry. The viewer cannot fill XFA forms.
    pub xfa: bool,
}

/// An item that stops PDF/A-2b. `page` is 0-based. `removable` items are fixed by conversion.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PdfaBlocker {
    pub page: Option<u32>,
    pub code: String,
    pub detail: String,
    pub removable: bool,
}

pub const TILE_SIZE: u32 = 512;

/// Raw RGBA bitmap, row-major, top-down.
#[derive(Debug, Clone, PartialEq)]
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

/// Where a link leads. `left` and `top` are the top-left corner of the destination view in PDF points from the
/// top-left of the displayed target page, each `None` where the view leaves it open (`/Fit` names neither).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LinkTarget {
    Page {
        page: u32,
        left: Option<f32>,
        top: Option<f32>,
    },
    Uri {
        uri: String,
    },
}

/// A search match. Rects are in PDF points from the top-left corner of the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    pub page: u32,
    pub rects: Vec<[f32; 4]>,
}

pub const SEARCH_MAX_HITS: usize = 2000;

/// Text of a character range. Rects are `[x, y, width, height]` in PDF points from the top-left corner, one per line. `count` is the number of characters on the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextSpan {
    pub text: String,
    pub rects: Vec<[f32; 4]>,
    pub count: u32,
}

/// A word of the page text. `rect` is `[x, y, width, height]` in PDF points from the top-left corner of the
/// displayed page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextWord {
    pub text: String,
    pub rect: [f32; 4],
}

/// Unit that `unit_bounds` expands a character index to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextUnit {
    Word,
    Line,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutlineItem {
    pub title: String,
    pub page: Option<u32>,
    /// Left and top of the destination view, as in [`LinkTarget::Page`].
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub children: Vec<OutlineItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageEdit {
    RotateCw,
    RotateCcw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkupKind {
    Highlight,
    Underline,
    Strikeout,
}

/// One recognized word. `rect` is `[x, y, w, h]` in bitmap pixels from the top-left.
#[derive(Debug, Clone, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub rect: [f32; 4],
}

/// A box on a page in PDF points, origin top-left. `page` is 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SyncTarget {
    pub page: u32,
    pub rect: [f32; 4],
}

/// A source position. `column` is 0: the SyncTeX format stores no columns.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLocation {
    pub file: std::path::PathBuf,
    pub line: u32,
    pub column: u32,
}
