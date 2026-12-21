use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub mod components;

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum DomainError {
    #[error("{}", self.code())]
    FileUnreadable(String),
    #[error("{}", self.code())]
    PdfInvalid(String),
    #[error("{}", self.code())]
    PasswordRequired,
    #[error("{}", self.code())]
    UnknownDoc,
    #[error("{}", self.code())]
    PageOutOfRange,
    #[error("{}", self.code())]
    PdfaBlocked(String),
    #[error("{}", self.code())]
    SyncTexInvalid(String),
    #[error("{}", self.code())]
    PathNotAuthorized,
    #[error("{}", self.code())]
    OcrNotInstalled,
    #[error("{}", self.code())]
    OcrLanguageMissing,
    #[error("{}", self.code())]
    OcrTimeout,
    #[error("{}", self.code())]
    OcrCancelled,
    #[error("{}", self.code())]
    ComponentUrlNotAllowed,
    #[error("{}", self.code())]
    ComponentUnavailable,
    #[error("{}", self.code())]
    ComponentHashMismatch,
    #[error("{}", self.code())]
    ComponentUnsafeArchive(String),
    #[error("{}", self.code())]
    ComponentTooLarge,
    #[error("{}", self.code())]
    ComponentDownload(String),
    #[error("{}", self.code())]
    ComponentCancelled,
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::FileUnreadable(_) => "file.unreadable",
            Self::PdfInvalid(_) => "pdf.invalid",
            Self::PasswordRequired => "pdf.password_required",
            Self::UnknownDoc => "doc.unknown",
            Self::PageOutOfRange => "page.out_of_range",
            Self::PdfaBlocked(_) => "pdfa.blocked",
            Self::SyncTexInvalid(_) => "synctex.invalid",
            Self::PathNotAuthorized => "file.not_authorized",
            Self::OcrNotInstalled => "ocr.not_installed",
            Self::OcrLanguageMissing => "ocr.language_missing",
            Self::OcrTimeout => "ocr.timeout",
            Self::OcrCancelled => "ocr.cancelled",
            Self::ComponentUrlNotAllowed => "component.url_not_allowed",
            Self::ComponentUnavailable => "component.unavailable",
            Self::ComponentHashMismatch => "component.hash_mismatch",
            Self::ComponentUnsafeArchive(_) => "component.unsafe_archive",
            Self::ComponentTooLarge => "component.too_large",
            Self::ComponentDownload(_) => "component.download_failed",
            Self::ComponentCancelled => "component.cancelled",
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

/// Port: parse and render PDF documents. Implemented in `annowltate-pdf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkupKind {
    Highlight,
    Underline,
    Strikeout,
}

pub trait PdfEngine: Send + Sync {
    fn open(&self, id: DocId, rev: u32, name: &str, bytes: Arc<[u8]>) -> Result<DocInfo> {
        self.open_with_password(id, rev, name, bytes, None)
    }
    /// Like `open`, with the user password for an encrypted document. A wrong or missing password is `PasswordRequired`.
    fn open_with_password(
        &self,
        id: DocId,
        rev: u32,
        name: &str,
        bytes: Arc<[u8]>,
        password: Option<&str>,
    ) -> Result<DocInfo>;
    fn render(&self, id: DocId, page: u32, scale: f32) -> Result<Bitmap>;
    /// Render tile `(x, y)` of the page at `scale`. Tiles are `TILE_SIZE` px squares; edge tiles are smaller.
    fn render_tile(&self, id: DocId, page: u32, scale: f32, x: u32, y: u32) -> Result<Bitmap> {
        self.render_tile_with(id, page, scale, x, y, true)
    }
    /// Like `render_tile`, but `annotations: false` leaves annotation appearances out.
    fn render_tile_with(
        &self,
        id: DocId,
        page: u32,
        scale: f32,
        x: u32,
        y: u32,
        annotations: bool,
    ) -> Result<Bitmap>;
    /// Links of one page. Only page jumps and http, https or mailto URIs are returned.
    fn links(&self, id: DocId, page: u32) -> Result<Vec<Link>>;
    /// Document outline as a tree. Empty if the document has none.
    fn outline(&self, id: DocId) -> Result<Vec<OutlineItem>>;
    /// All matches in page order, capped at `SEARCH_MAX_HITS`. Rects are `[x, y, width, height]`.
    fn search(&self, id: DocId, query: &str, match_case: bool) -> Result<Vec<SearchHit>>;
    /// Add a text markup over `rects` (`[x, y, width, height]` from the top-left, PDF points). `author` goes to `/T`; empty means `Anonymous`.
    fn add_markup(
        &self,
        id: DocId,
        page: u32,
        kind: MarkupKind,
        rects: &[[f32; 4]],
        rgb: [u8; 3],
        author: &str,
    ) -> Result<()>;
    /// Text line rects whose characters have their center inside `rect`. Same coordinates as `add_markup`.
    fn snap_text(&self, id: DocId, page: u32, rect: [f32; 4]) -> Result<Vec<[f32; 4]>>;
    /// Text of the characters whose center is inside `rect`. Lines are joined with `\n`.
    fn text_in(&self, id: DocId, page: u32, rect: [f32; 4]) -> Result<String>;
    /// Index of the character nearest to `point` (`[x, y]` from the top-left, PDF points). `None` if the page has no character.
    fn char_at(&self, id: DocId, page: u32, point: [f32; 2]) -> Result<Option<u32>>;
    /// Text and line rects of the characters `start..=end`. The end is clamped to the page.
    fn text_span(&self, id: DocId, page: u32, start: u32, end: u32) -> Result<TextSpan>;
    /// REQ-VIW-285: the words of the page in text order, split at white space, line breaks and wide gaps.
    fn text_words(&self, id: DocId, page: u32) -> Result<Vec<TextWord>>;
    /// Inclusive character range of the word or line that holds character `index`. `None` if that character has no text.
    fn unit_bounds(
        &self,
        id: DocId,
        page: u32,
        index: u32,
        unit: TextUnit,
    ) -> Result<Option<[u32; 2]>>;
    /// Rotate or delete one page. The last page cannot be deleted.
    fn edit_page(&self, id: DocId, page: u32, edit: PageEdit) -> Result<()>;
    /// Serialize the document with all edits.
    fn save(&self, id: DocId) -> Result<Vec<u8>>;
    fn close(&self, id: DocId);
}

pub const RECENT_MAX: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    pub page: u32,
    pub zoom: f32,
}

/// One open tab of the last session. The core sets `path`. The WebView never sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionTab {
    pub path: String,
    pub group: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    pub page: u32,
    pub zoom: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionGroup {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
}

/// Tabs in tab bar order, with groups and the index of the active tab.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<SessionTab>,
    #[serde(default)]
    pub groups: Vec<SessionGroup>,
    pub active: Option<usize>,
}

/// What the application does with the last session at start (REQ-TAB-160, REQ-TAB-161, REQ-TAB-162).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionStart {
    #[default]
    Restore,
    Ask,
    Empty,
}

/// Reads the former `restore_session` flag: `true` restores, `false` starts empty.
fn session_start_compat<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<SessionStart, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Compat {
        Flag(bool),
        Mode(SessionStart),
    }
    Ok(match Compat::deserialize(d)? {
        Compat::Flag(true) => SessionStart::Restore,
        Compat::Flag(false) => SessionStart::Empty,
        Compat::Mode(mode) => mode,
    })
}

pub const SETTLE_MIN_MS: u64 = 100;
pub const SETTLE_MAX_MS: u64 = 5000;
pub const SETTLE_DEFAULT_MS: u64 = 300;

fn settle_default() -> u64 {
    SETTLE_DEFAULT_MS
}

/// Persistent user state. Most recent file first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub recent: Vec<RecentFile>,
    #[serde(default)]
    pub session: Session,
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    #[serde(default)]
    pub signatures: Vec<String>,
    /// Editor for inverse search: program, then arguments. `%f`, `%l`, `%c` are replaced.
    #[serde(default)]
    pub synctex_editor: Vec<String>,
    #[serde(
        alias = "restore_session",
        default,
        deserialize_with = "session_start_compat"
    )]
    pub session_start: SessionStart,
    /// Session of the last launch or action that had tabs. Kept while `session_start` is not `Restore`.
    #[serde(default)]
    pub last_session: Session,
    /// Groups saved and closed by the user. Each entry holds one group and its tabs (REQ-TAB-114).
    #[serde(default)]
    pub saved_groups: Vec<Session>,
    #[serde(default = "settle_default")]
    pub settle_ms: u64,
    /// Last window position and size: x, y, width, height in physical pixels.
    #[serde(default)]
    pub window: Option<[i32; 4]>,
    /// Whether the last window was maximised. Restored on start (REQ-PLT-140).
    #[serde(default)]
    pub window_maximized: bool,
    /// Name written to `/T` of every annotation the application creates.
    #[serde(default)]
    pub author: String,
    /// Stored interface language tag. Empty means the system default.
    #[serde(default)]
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            session: Session::default(),
            allowed_domains: Vec::new(),
            signatures: Vec::new(),
            synctex_editor: Vec::new(),
            session_start: SessionStart::Restore,
            last_session: Session::default(),
            saved_groups: Vec::new(),
            settle_ms: SETTLE_DEFAULT_MS,
            window: None,
            window_maximized: false,
            author: String::new(),
            language: String::new(),
        }
    }
}

impl Settings {
    /// Settle interval for live reload, kept inside 100 ms to 5000 ms (REQ-LIV-40).
    pub fn settle(&self) -> u64 {
        self.settle_ms.clamp(SETTLE_MIN_MS, SETTLE_MAX_MS)
    }

    pub fn set_settle(&mut self, ms: u64) {
        self.settle_ms = ms.clamp(SETTLE_MIN_MS, SETTLE_MAX_MS);
    }

    /// Move `path` to the front, keeping its stored view. Cap the list at `RECENT_MAX`.
    pub fn touch(&mut self, path: &str) {
        let entry = match self.recent.iter().position(|r| r.path == path) {
            Some(i) => self.recent.remove(i),
            None => RecentFile {
                path: path.to_owned(),
                page: 0,
                zoom: 1.0,
            },
        };
        self.recent.insert(0, entry);
        self.recent.truncate(RECENT_MAX);
    }

    pub fn allow_domain(&mut self, host: &str) {
        if !self.allowed_domains.iter().any(|d| d == host) {
            self.allowed_domains.push(host.to_owned());
        }
    }

    pub fn set_view(&mut self, path: &str, page: u32, zoom: f32) {
        if let Some(r) = self.recent.iter_mut().find(|r| r.path == path) {
            r.page = page;
            r.zoom = zoom;
        }
    }

    pub fn view(&self, path: &str) -> Option<(u32, f32)> {
        self.recent
            .iter()
            .find(|r| r.path == path)
            .map(|r| (r.page, r.zoom))
    }
}

/// One recognized word. `rect` is `[x, y, w, h]` in bitmap pixels from the top-left.
#[derive(Debug, Clone, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub rect: [f32; 4],
}

/// Port: text recognition. Implemented in `annowltate-ocr`.
pub trait Ocr: Send + Sync {
    /// `langs` are Tesseract codes such as `eng` and `deu`.
    fn recognize(&self, bitmap: &Bitmap, langs: &[String]) -> Result<Vec<OcrWord>>;
}

/// Port: persist `Settings`. Implemented in `annowltate-watch`.
pub trait SettingsStore: Send + Sync {
    /// Missing or unreadable state yields the defaults.
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> Result<()>;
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

/// Port: SyncTeX lookups on the bytes of a `.synctex.gz` or `.synctex` file. Implemented in `annowltate-synctex`.
pub trait SourceMap: Send + Sync {
    /// `pdf_dir` resolves relative source paths. `Ok(None)` if the file has no box for the line.
    fn forward(
        &self,
        data: &[u8],
        pdf_dir: &std::path::Path,
        source: &std::path::Path,
        line: u32,
    ) -> Result<Option<SyncTarget>>;
    /// `Ok(None)` if no box contains the point.
    fn inverse(
        &self,
        data: &[u8],
        pdf_dir: &std::path::Path,
        page: u32,
        x: f32,
        y: f32,
    ) -> Result<Option<SourceLocation>>;
}

/// Port: access to source files. Implemented in `annowltate-watch`.
pub trait SourceFiles: Send + Sync {
    /// Read the whole file and close it. No handle stays open.
    fn read_all(&self, path: &std::path::Path) -> Result<Vec<u8>>;
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    /// REQ-VIW-350
    #[test]
    fn recent_list_is_capped_and_most_recent_first() {
        let mut s = Settings::default();
        for i in 0..12 {
            s.touch(&format!("/f{i}.pdf"));
        }
        assert_eq!(s.recent.len(), RECENT_MAX);
        assert_eq!(s.recent[0].path, "/f11.pdf");
        s.touch("/f5.pdf");
        assert_eq!(s.recent[0].path, "/f5.pdf");
        assert_eq!(s.recent.len(), RECENT_MAX);
    }

    /// REQ-ANN-110
    #[test]
    fn author_defaults_to_empty() {
        assert_eq!(Settings::default().author, "");
    }

    /// REQ-VIW-340
    #[test]
    fn view_state_survives_reopen() {
        let mut s = Settings::default();
        s.touch("/a.pdf");
        s.set_view("/a.pdf", 7, 1.5);
        s.touch("/b.pdf");
        s.touch("/a.pdf");
        assert_eq!(s.view("/a.pdf"), Some((7, 1.5)));
        assert_eq!(s.view("/none.pdf"), None);
    }
}

#[cfg(test)]
mod error_code_tests {
    use super::*;

    /// REQ-VIW-80
    #[test]
    fn unreadable_file_code_is_stable_for_the_viewer() {
        assert_eq!(
            DomainError::FileUnreadable(String::new()).code(),
            "file.unreadable"
        );
    }

    #[test]
    fn every_error_code_is_namespace_dot_snake_case() {
        let pattern = regex::Regex::new(r"^[a-z]+\.[a-z]+(_[a-z]+)*$").unwrap();
        let all = [
            DomainError::FileUnreadable(String::new()),
            DomainError::PdfInvalid(String::new()),
            DomainError::PasswordRequired,
            DomainError::UnknownDoc,
            DomainError::PageOutOfRange,
            DomainError::PdfaBlocked(String::new()),
            DomainError::SyncTexInvalid(String::new()),
            DomainError::PathNotAuthorized,
            DomainError::OcrNotInstalled,
            DomainError::OcrLanguageMissing,
            DomainError::OcrTimeout,
            DomainError::OcrCancelled,
            DomainError::ComponentUrlNotAllowed,
            DomainError::ComponentUnavailable,
            DomainError::ComponentHashMismatch,
            DomainError::ComponentUnsafeArchive(String::new()),
            DomainError::ComponentTooLarge,
            DomainError::ComponentDownload(String::new()),
            DomainError::ComponentCancelled,
        ];
        for error in &all {
            assert!(pattern.is_match(error.code()), "{}", error.code());
            assert_eq!(error.to_string(), error.code());
        }
    }
}
