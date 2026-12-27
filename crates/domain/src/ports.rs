use crate::doc::{
    Bitmap, DocId, DocInfo, Link, MarkupKind, OcrWord, OutlineItem, PageEdit, SearchHit,
    SourceLocation, SyncTarget, TextSpan, TextUnit, TextWord,
};
use crate::error::Result;
use crate::settings::Settings;
use std::sync::Arc;

/// Port: parse and render PDF documents. Implemented in `annowltate-pdf`.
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
    /// Rotate one page clockwise or counter-clockwise.
    fn edit_page(&self, id: DocId, page: u32, edit: PageEdit) -> Result<()>;
    /// Serialize the document with all edits.
    fn save(&self, id: DocId) -> Result<Vec<u8>>;
    fn close(&self, id: DocId);
}

/// Port: text recognition. Implemented in `annowltate-ocr`.
pub trait Ocr: Send + Sync {
    /// `langs` are Tesseract codes such as `eng` and `deu`.
    fn recognize(&self, bitmap: &Bitmap, langs: &[String]) -> Result<Vec<OcrWord>>;

    /// Like `recognize`, but stops early when `cancelled` returns true.
    fn recognize_cancellable(
        &self,
        bitmap: &Bitmap,
        langs: &[String],
        _cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<OcrWord>> {
        self.recognize(bitmap, langs)
    }
}

/// Port: persist `Settings`. Implemented in `annowltate-watch`.
pub trait SettingsStore: Send + Sync {
    /// Missing or unreadable state yields the defaults.
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings) -> Result<()>;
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
