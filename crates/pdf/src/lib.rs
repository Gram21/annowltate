//! pdfium adapter. One actor thread owns `Pdfium` and every loaded document.
use annowltate_domain::{
    Bitmap, DocId, DocInfo, DomainError, Link, LinkTarget, MarkupKind, OutlineItem, PageEdit,
    PageSize, PdfEngine, Result, SearchHit, TextSpan, TextUnit, TextWord, SEARCH_MAX_HITS,
    TILE_SIZE,
};
use pdfium_render::prelude::*;

// Layer 0: leaf utilities (zero sibling feature imports)
mod gc;
mod geom;
mod icc;
mod util;

// Layer 1: format helpers (depend only on Layer 0)
mod incremental;
mod xmp;

// Layer 2: feature modules (zero cycles, no feature-to-feature utility grabbing)
mod annots;
mod forms;
mod meta;
mod ocr;
mod pages;
mod pdfa;
mod props;
mod redact;

// Layer 3: Pdfium engine helpers
mod pdfium_util;
mod select;

pub use annots::{
    add as add_annotation, add_image, embed_image, list as list_annotations,
    move_at as move_annotation_at, remove_at as remove_annotation_at,
    remove_index as remove_annotation_index, reply as reply_annotation,
    resize_at as resize_annotation_at, restyle_at as restyle_annotation_at,
    set_contents as set_annotation_contents, Annot as AnnotationItem, Shape,
};
pub use forms::{
    all_fields as all_form_fields, fields as form_fields, flatten as flatten_form,
    reset as reset_form, set_field as set_form_field, Field as FormField,
};
pub use icc::srgb_icc;
pub use incremental::{append_update, has_digital_signature};
pub use meta::{metadata, set_metadata};
pub use ocr::add_text_layer;
pub use pages::{insert, merge, moved_order, page_count, rebuild, split};
pub use pdfa::{check as pdfa_check, convert as pdfa_convert};
pub use props::{metadata_all, properties, touch_mod_date, xmp_packet, Conflict, Properties};
pub use redact::{burn, flatten_page, remove_under_marks, sanitize};
pub use xmp::claims_pdfa;

use geom::Geometry;
use pdfium_util::{page_geometry, page_of, shown};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread;
use std::time::Duration;

type Reply<T> = Sender<Result<T>>;

/// REQ-TAB-190: clean documents beyond this count close their pdfium handle. Their bytes stay.
const OPEN_HANDLES: usize = 8;

/// REQ-NFR-30: bounded LRU cache for rendered pages and tiles shared between callers and the actor.
const RASTER_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;
/// Pages up to this pixel count (~32 MB RGBA, covering up to ~200% zoom on Retina) are rendered
/// once as a whole page and sliced into tiles on demand, avoiding repeated PDFium display-list passes.
pub const FULL_PAGE_CACHE_MAX_PIXELS: u64 = 8_000_000;
/// Idle grace period before the actor speculatively pre-renders adjacent pages in the scroll direction.
const PREFETCH_IDLE_MS: u64 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RenderKey {
    doc: DocId,
    page: u32,
    scale_bits: u32,
    annotations: bool,
    tile: Option<(u32, u32)>,
}

#[derive(Clone)]
struct CachedBitmap {
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
}

#[derive(Default)]
struct RenderCache {
    entries: HashMap<RenderKey, CachedBitmap>,
    order: VecDeque<RenderKey>,
    bytes: usize,
}

impl RenderCache {
    fn peek(&self, key: RenderKey) -> Option<CachedBitmap> {
        self.entries.get(&key).cloned()
    }

    fn get(&mut self, key: RenderKey) -> Option<CachedBitmap> {
        let hit = self.entries.get(&key)?.clone();
        self.order.retain(|k| *k != key);
        self.order.push_back(key);
        Some(hit)
    }

    fn insert(&mut self, key: RenderKey, bmp: CachedBitmap) {
        let size = bmp.rgba.len();
        if size > RASTER_CACHE_MAX_BYTES {
            return;
        }
        if let Some(old) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.rgba.len());
            self.order.retain(|k| *k != key);
        }
        while self.bytes + size > RASTER_CACHE_MAX_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(evicted.rgba.len());
            }
        }
        self.bytes += size;
        self.entries.insert(key, bmp);
        self.order.push_back(key);
    }

    fn invalidate_doc(&mut self, doc: DocId) {
        let mut removed = 0usize;
        self.entries.retain(|k, v| {
            if k.doc == doc {
                removed += v.rgba.len();
                false
            } else {
                true
            }
        });
        self.bytes = self.bytes.saturating_sub(removed);
        self.order.retain(|k| k.doc != doc);
    }
}

struct PageTextEntry {
    norm: String,
    dehyphen: Option<String>,
}

#[derive(Default)]
struct SearchIndex {
    docs: HashMap<DocId, Vec<Option<PageTextEntry>>>,
}

impl SearchIndex {
    fn invalidate_doc(&mut self, doc: DocId) {
        self.docs.remove(&doc);
    }
}

fn normalize_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch == '\u{00AD}' {
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        prev_space = false;
        match ch {
            '\u{FB00}' => out.push_str("ff"),
            '\u{FB01}' => out.push_str("fi"),
            '\u{FB02}' => out.push_str("fl"),
            '\u{FB03}' => out.push_str("ffi"),
            '\u{FB04}' => out.push_str("ffl"),
            'ß' => out.push_str("ss"),
            _ => {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

fn page_text_entry(raw: &str) -> PageTextEntry {
    let norm = normalize_text(raw);
    let dehyphen = norm.contains("- ").then(|| norm.replace("- ", ""));
    PageTextEntry { norm, dehyphen }
}

fn page_may_match(entry: &PageTextEntry, norm_query: &str) -> bool {
    if norm_query.is_empty() {
        return true;
    }
    entry.norm.contains(norm_query)
        || entry
            .dehyphen
            .as_deref()
            .is_some_and(|d| d.contains(norm_query))
}

#[derive(Clone, Copy)]
struct PrefetchHint {
    doc: DocId,
    last_page: u32,
    next_page: i64,
    scale: f32,
    annotations: bool,
    dir: i64,
    remaining: u8,
}

enum PopResult {
    Msg(Msg),
    Idle,
    Closed,
}

#[derive(Default)]
struct QueueState {
    high: VecDeque<Msg>,
    low: VecDeque<Msg>,
    closed: bool,
}

struct ActorQueue {
    state: Mutex<QueueState>,
    ready: Condvar,
}

impl ActorQueue {
    fn new() -> Self {
        Self {
            state: Mutex::new(QueueState::default()),
            ready: Condvar::new(),
        }
    }

    fn push(&self, msg: Msg) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| DomainError::PdfInvalid("actor stopped".into()))?;
        if state.closed {
            return Err(DomainError::PdfInvalid("actor stopped".into()));
        }
        if msg.is_background() {
            state.low.push_back(msg);
        } else {
            state.high.push_back(msg);
        }
        self.ready.notify_one();
        Ok(())
    }

    fn pop(&self) -> Option<Msg> {
        let mut state = self.state.lock().ok()?;
        loop {
            if let Some(msg) = state.high.pop_front().or_else(|| state.low.pop_front()) {
                return Some(msg);
            }
            if state.closed {
                return None;
            }
            state = self.ready.wait(state).ok()?;
        }
    }

    fn pop_idle(&self, timeout: Duration) -> PopResult {
        let Ok(mut state) = self.state.lock() else {
            return PopResult::Closed;
        };
        if let Some(msg) = state.high.pop_front().or_else(|| state.low.pop_front()) {
            return PopResult::Msg(msg);
        }
        if state.closed {
            return PopResult::Closed;
        }
        let Ok((guard, _)) = self.ready.wait_timeout(state, timeout) else {
            return PopResult::Closed;
        };
        state = guard;
        if let Some(msg) = state.high.pop_front().or_else(|| state.low.pop_front()) {
            return PopResult::Msg(msg);
        }
        if state.closed {
            return PopResult::Closed;
        }
        PopResult::Idle
    }

    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            self.ready.notify_all();
        }
    }
}

/// REQ-TAB-190: the source bytes of each open document. A pdfium handle is rebuilt from them.
#[derive(Default)]
struct Sources {
    bytes: HashMap<DocId, (Arc<[u8]>, Option<String>)>,
    /// Least recently used first.
    recent: Vec<DocId>,
    /// Edits that exist only in the pdfium document. Such a handle never closes.
    dirty: HashSet<DocId>,
}

impl Sources {
    fn touch(&mut self, id: DocId) {
        if self.bytes.contains_key(&id) {
            self.recent.retain(|d| *d != id);
            self.recent.push(id);
        }
    }

    fn forget(&mut self, id: DocId) {
        self.bytes.remove(&id);
        self.dirty.remove(&id);
        self.recent.retain(|d| *d != id);
    }

    fn evict<T>(&self, docs: &mut HashMap<DocId, T>) {
        let stale: Vec<DocId> = self
            .recent
            .iter()
            .rev()
            .copied()
            .filter(|id| docs.contains_key(id) && !self.dirty.contains(id))
            .skip(OPEN_HANDLES)
            .collect();
        for id in stale {
            docs.remove(&id);
        }
    }
}

enum Msg {
    Open {
        id: DocId,
        rev: u32,
        name: String,
        bytes: Arc<[u8]>,
        password: Option<String>,
        reply: Reply<DocInfo>,
    },
    Render {
        id: DocId,
        page: u32,
        scale: f32,
        tile: Option<(u32, u32)>,
        annotations: bool,
        reply: Reply<Bitmap>,
    },
    RenderPageFrame {
        id: DocId,
        page: u32,
        scale: f32,
        annotations: bool,
        reply: Reply<Vec<u8>>,
    },
    RenderTileFrame {
        id: DocId,
        page: u32,
        scale: f32,
        x: u32,
        y: u32,
        annotations: bool,
        reply: Reply<Vec<u8>>,
    },
    Links {
        id: DocId,
        page: u32,
        reply: Reply<Vec<Link>>,
    },
    Outline {
        id: DocId,
        reply: Reply<Vec<OutlineItem>>,
    },
    Search {
        id: DocId,
        query: String,
        match_case: bool,
        reply: Reply<Vec<SearchHit>>,
    },
    EditPage {
        id: DocId,
        page: u32,
        edit: PageEdit,
        reply: Reply<()>,
    },
    Markup {
        id: DocId,
        page: u32,
        kind: MarkupKind,
        rects: Vec<[f32; 4]>,
        rgb: [u8; 3],
        author: String,
        reply: Reply<()>,
    },
    Snap {
        id: DocId,
        page: u32,
        rect: [f32; 4],
        reply: Reply<Vec<[f32; 4]>>,
    },
    Text {
        id: DocId,
        page: u32,
        rect: [f32; 4],
        reply: Reply<String>,
    },
    CharAt {
        id: DocId,
        page: u32,
        point: [f32; 2],
        reply: Reply<Option<u32>>,
    },
    Span {
        id: DocId,
        page: u32,
        start: u32,
        end: u32,
        reply: Reply<TextSpan>,
    },
    Words {
        id: DocId,
        page: u32,
        reply: Reply<Vec<TextWord>>,
    },
    Unit {
        id: DocId,
        page: u32,
        index: u32,
        unit: TextUnit,
        reply: Reply<Option<[u32; 2]>>,
    },
    Save {
        id: DocId,
        reply: Reply<Vec<u8>>,
    },
    Close {
        id: DocId,
    },
    #[cfg(test)]
    Handle {
        id: DocId,
        reply: Reply<bool>,
    },
}

impl Msg {
    fn is_background(&self) -> bool {
        match self {
            Msg::Links { .. } | Msg::Outline { .. } | Msg::Search { .. } | Msg::Words { .. } => {
                true
            }
            Msg::Span { start: 0, end, .. } => *end >= 0x7fff_ff00,
            _ => false,
        }
    }

    fn doc(&self) -> Option<DocId> {
        match self {
            Msg::Render { id, .. }
            | Msg::RenderPageFrame { id, .. }
            | Msg::RenderTileFrame { id, .. }
            | Msg::Links { id, .. }
            | Msg::Outline { id, .. }
            | Msg::Search { id, .. }
            | Msg::EditPage { id, .. }
            | Msg::Markup { id, .. }
            | Msg::Snap { id, .. }
            | Msg::Text { id, .. }
            | Msg::CharAt { id, .. }
            | Msg::Span { id, .. }
            | Msg::Words { id, .. }
            | Msg::Unit { id, .. }
            | Msg::Save { id, .. } => Some(*id),
            Msg::Open { .. } | Msg::Close { .. } => None,
            #[cfg(test)]
            Msg::Handle { .. } => None,
        }
    }
}

struct Actor<'a> {
    pdfium: &'a Pdfium,
    docs: HashMap<DocId, PdfDocument<'a>>,
    sources: Sources,
    cache: Arc<RwLock<RenderCache>>,
    clean_bytes: Arc<RwLock<HashMap<DocId, Arc<[u8]>>>>,
    glyphs: select::GlyphCache,
    search_index: SearchIndex,
    prefetch: Option<PrefetchHint>,
}

impl<'a> Actor<'a> {
    fn new(
        pdfium: &'a Pdfium,
        cache: Arc<RwLock<RenderCache>>,
        clean_bytes: Arc<RwLock<HashMap<DocId, Arc<[u8]>>>>,
    ) -> Self {
        Self {
            pdfium,
            docs: HashMap::new(),
            sources: Sources::default(),
            cache,
            clean_bytes,
            glyphs: select::GlyphCache::default(),
            search_index: SearchIndex::default(),
            prefetch: None,
        }
    }

    fn invalidate_doc(&mut self, id: DocId) {
        if let Ok(mut cache) = self.cache.write() {
            cache.invalidate_doc(id);
        }
        self.glyphs.invalidate_doc(id);
        self.search_index.invalidate_doc(id);
        if self.prefetch.is_some_and(|p| p.doc == id) {
            self.prefetch = None;
        }
    }

    fn record_prefetch(&mut self, id: DocId, page: u32, scale: f32, annotations: bool) {
        if scale < 0.75 {
            // Skip prefetching low-res thumbnails / backdrops; focus on reading-scale pages.
            return;
        }
        let dir = match self.prefetch {
            Some(prev)
                if prev.doc == id
                    && prev.scale.to_bits() == scale.to_bits()
                    && prev.last_page != page =>
            {
                if page > prev.last_page {
                    1
                } else {
                    -1
                }
            }
            Some(prev) if prev.doc == id && prev.last_page == page => prev.dir,
            _ => 1,
        };
        self.prefetch = Some(PrefetchHint {
            doc: id,
            last_page: page,
            next_page: i64::from(page) + dir,
            scale,
            annotations,
            dir,
            remaining: 2,
        });
    }

    fn step_prefetch(&mut self) {
        let Some(mut hint) = self.prefetch else {
            return;
        };
        if hint.remaining == 0 {
            self.prefetch = None;
            return;
        }
        if hint.next_page < 0 {
            self.prefetch = None;
            return;
        }
        let page = hint.next_page as u32;
        hint.next_page += hint.dir;
        hint.remaining -= 1;
        self.prefetch = (hint.remaining > 0).then_some(hint);

        let full_key = RenderKey {
            doc: hint.doc,
            page,
            scale_bits: hint.scale.to_bits(),
            annotations: hint.annotations,
            tile: None,
        };
        if self
            .cache
            .read()
            .ok()
            .is_some_and(|c| c.peek(full_key).is_some())
        {
            return;
        }
        let Some(doc) = self.docs.get(&hint.doc) else {
            self.prefetch = None;
            return;
        };
        if page >= u32::try_from(doc.pages().len()).unwrap_or(0) {
            self.prefetch = None;
            return;
        }
        let _ = render_full_page_into_cache(
            &self.docs,
            &self.cache,
            hint.doc,
            page,
            hint.scale,
            hint.annotations,
        );
    }

    fn run(mut self, queue: Arc<ActorQueue>) {
        loop {
            let next = if self.prefetch.is_some_and(|p| p.remaining > 0) {
                queue.pop_idle(Duration::from_millis(PREFETCH_IDLE_MS))
            } else {
                match queue.pop() {
                    Some(msg) => PopResult::Msg(msg),
                    None => PopResult::Closed,
                }
            };
            match next {
                PopResult::Msg(msg) => {
                    self.handle(msg);
                    self.sources.evict(&mut self.docs);
                }
                PopResult::Idle => {
                    self.step_prefetch();
                }
                PopResult::Closed => break,
            }
        }
    }

    fn handle(&mut self, msg: Msg) {
        if let Some(id) = msg.doc() {
            self.sources.touch(id);
            ensure(self.pdfium, &mut self.docs, &self.sources, id);
        }
        match msg {
            Msg::Open {
                id,
                rev,
                name,
                bytes,
                password,
                reply,
            } => {
                let (result, has_shown) = open(
                    self.pdfium,
                    &mut self.docs,
                    id,
                    rev,
                    &name,
                    bytes.clone(),
                    password.as_deref(),
                );
                if result.is_ok() {
                    self.invalidate_doc(id);
                    self.sources.bytes.insert(id, (bytes.clone(), password));
                    self.sources.dirty.remove(&id);
                    self.sources.touch(id);
                    if let Ok(mut map) = self.clean_bytes.write() {
                        if has_shown {
                            map.remove(&id);
                        } else {
                            map.insert(id, bytes);
                        }
                    }
                }
                let _ = reply.send(result);
            }
            Msg::Render {
                id,
                page,
                scale,
                tile,
                annotations,
                reply,
            } => {
                let result = render(&self.docs, &self.cache, id, page, scale, tile, annotations);
                if result.is_ok() && tile.is_some() {
                    self.record_prefetch(id, page, scale, annotations);
                }
                let _ = reply.send(result);
            }
            Msg::RenderPageFrame {
                id,
                page,
                scale,
                annotations,
                reply,
            } => {
                let result = render_full_page_into_cache(
                    &self.docs,
                    &self.cache,
                    id,
                    page,
                    scale,
                    annotations,
                )
                .map(|cached| frame_from_rgba(cached.width, cached.height, &cached.rgba));
                if result.is_ok() {
                    self.record_prefetch(id, page, scale, annotations);
                }
                let _ = reply.send(result);
            }
            Msg::RenderTileFrame {
                id,
                page,
                scale,
                x,
                y,
                annotations,
                reply,
            } => {
                let result = render_tile_frame_inner(
                    &self.docs,
                    &self.cache,
                    id,
                    page,
                    scale,
                    x,
                    y,
                    annotations,
                );
                if result.is_ok() {
                    self.record_prefetch(id, page, scale, annotations);
                }
                let _ = reply.send(result);
            }
            Msg::Links { id, page, reply } => {
                let _ = reply.send(links(&self.docs, id, page));
            }
            Msg::Outline { id, reply } => {
                let _ = reply.send(outline(&self.docs, id));
            }
            Msg::Search {
                id,
                query,
                match_case,
                reply,
            } => {
                let _ = reply.send(search(
                    &self.docs,
                    &mut self.search_index,
                    id,
                    &query,
                    match_case,
                ));
            }
            Msg::EditPage {
                id,
                page,
                edit,
                reply,
            } => {
                let result = edit_page(&self.docs, id, page, edit);
                if result.is_ok() {
                    self.invalidate_doc(id);
                    self.sources.dirty.insert(id);
                    if let Ok(mut map) = self.clean_bytes.write() {
                        map.remove(&id);
                    }
                }
                let _ = reply.send(result);
            }
            Msg::Markup {
                id,
                page,
                kind,
                rects,
                rgb,
                author,
                reply,
            } => {
                let result = markup(
                    self.pdfium,
                    &mut self.docs,
                    &mut self.sources,
                    id,
                    page,
                    kind,
                    &rects,
                    rgb,
                    &author,
                );
                if result.is_ok() {
                    self.invalidate_doc(id);
                    if let Ok(mut map) = self.clean_bytes.write() {
                        if let Some((bytes, _)) = self.sources.bytes.get(&id) {
                            map.insert(id, Arc::clone(bytes));
                        }
                    }
                }
                let _ = reply.send(result);
            }
            Msg::Snap {
                id,
                page,
                rect,
                reply,
            } => {
                let _ = reply.send(select::snap_text(
                    &self.docs,
                    &mut self.glyphs,
                    id,
                    page,
                    rect,
                ));
            }
            Msg::Text {
                id,
                page,
                rect,
                reply,
            } => {
                let _ = reply.send(select::text_in(
                    &self.docs,
                    &mut self.glyphs,
                    id,
                    page,
                    rect,
                ));
            }
            Msg::CharAt {
                id,
                page,
                point,
                reply,
            } => {
                let _ = reply.send(select::char_at(
                    &self.docs,
                    &mut self.glyphs,
                    id,
                    page,
                    point,
                ));
            }
            Msg::Span {
                id,
                page,
                start,
                end,
                reply,
            } => {
                let _ = reply.send(select::text_span(
                    &self.docs,
                    &mut self.glyphs,
                    id,
                    page,
                    start,
                    end,
                ));
            }
            Msg::Words { id, page, reply } => {
                let _ = reply.send(select::text_words(&self.docs, &mut self.glyphs, id, page));
            }
            Msg::Unit {
                id,
                page,
                index,
                unit,
                reply,
            } => {
                let _ = reply.send(select::unit_bounds(
                    &self.docs,
                    &mut self.glyphs,
                    id,
                    page,
                    index,
                    unit,
                ));
            }
            Msg::Save { id, reply } => {
                if !self.sources.dirty.contains(&id) {
                    if let Ok(map) = self.clean_bytes.read() {
                        if let Some(bytes) = map.get(&id) {
                            let _ = reply.send(Ok(bytes.to_vec()));
                            return;
                        }
                    }
                }
                let _ = reply.send(self.docs.get(&id).ok_or(DomainError::UnknownDoc).and_then(
                    |d| {
                        d.save_to_bytes()
                            .map_err(|e| DomainError::PdfInvalid(e.to_string()))
                    },
                ));
            }
            Msg::Close { id } => {
                self.invalidate_doc(id);
                if let Ok(mut map) = self.clean_bytes.write() {
                    map.remove(&id);
                }
                self.docs.remove(&id);
                self.sources.forget(id);
            }
            #[cfg(test)]
            Msg::Handle { id, reply } => {
                let _ = reply.send(Ok(self.docs.contains_key(&id)));
            }
        }
    }
}

pub struct PdfiumEngine {
    queue: Arc<ActorQueue>,
    cache: Arc<RwLock<RenderCache>>,
    clean_bytes: Arc<RwLock<HashMap<DocId, Arc<[u8]>>>>,
}

impl Drop for PdfiumEngine {
    fn drop(&mut self) {
        self.queue.close();
    }
}

impl PdfiumEngine {
    /// `lib_dir` holds the pdfium shared library.
    pub fn new(lib_dir: &Path) -> std::result::Result<Self, String> {
        let lib = Pdfium::pdfium_platform_library_name_at_path(lib_dir);
        let bindings = match Pdfium::bind_to_library(lib) {
            Ok(b) => Some(b),
            Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => None,
            Err(e) => return Err(e.to_string()),
        };
        let queue = Arc::new(ActorQueue::new());
        let cache = Arc::new(RwLock::new(RenderCache::default()));
        let clean_bytes = Arc::new(RwLock::new(HashMap::new()));
        let worker_queue = Arc::clone(&queue);
        let worker_cache = Arc::clone(&cache);
        let worker_clean = Arc::clone(&clean_bytes);
        thread::Builder::new()
            .name("pdfium-actor".into())
            .spawn(move || {
                let pdfium = bindings.map_or_else(Pdfium::default, Pdfium::new);
                Actor::new(&pdfium, worker_cache, worker_clean).run(worker_queue);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            queue,
            cache,
            clean_bytes,
        })
    }

    fn call<T>(&self, make: impl FnOnce(Reply<T>) -> Msg) -> Result<T> {
        let (reply, rx) = channel();
        self.queue.push(make(reply))?;
        rx.recv()
            .map_err(|_| DomainError::PdfInvalid("actor stopped".into()))?
    }

    /// Zero-copy document bytes when clean, falling back to `save` when edited in memory.
    pub fn bytes_arc(&self, id: DocId) -> Result<Arc<[u8]>> {
        if let Ok(map) = self.clean_bytes.read() {
            if let Some(bytes) = map.get(&id) {
                return Ok(Arc::clone(bytes));
            }
        }
        self.save(id).map(Arc::from)
    }

    /// Renders tile `(x, y)` into the wire frame format (`[width_le, height_le, rgba]`),
    /// serving cache hits directly on the caller's thread without touching the PDFium actor.
    pub fn render_tile_frame(
        &self,
        id: DocId,
        page: u32,
        scale: f32,
        x: u32,
        y: u32,
        annotations: bool,
    ) -> Result<Vec<u8>> {
        let full_key = RenderKey {
            doc: id,
            page,
            scale_bits: scale.to_bits(),
            annotations,
            tile: None,
        };
        if let Ok(cache) = self.cache.read() {
            if let Some(cached) = cache.peek(full_key) {
                drop(cache);
                return slice_tile_frame(&cached, x, y);
            }
            let tile_key = RenderKey {
                tile: Some((x, y)),
                ..full_key
            };
            if let Some(cached) = cache.peek(tile_key) {
                drop(cache);
                return Ok(frame_from_rgba(cached.width, cached.height, &cached.rgba));
            }
        }
        self.call(|reply| Msg::RenderTileFrame {
            id,
            page,
            scale,
            x,
            y,
            annotations,
            reply,
        })
    }

    /// Renders a whole page into the wire frame format (`[width_le, height_le, rgba]`) when it
    /// fits within `FULL_PAGE_CACHE_MAX_PIXELS`, serving cache hits without touching the actor.
    pub fn render_page_frame(
        &self,
        id: DocId,
        page: u32,
        scale: f32,
        annotations: bool,
    ) -> Result<Vec<u8>> {
        let full_key = RenderKey {
            doc: id,
            page,
            scale_bits: scale.to_bits(),
            annotations,
            tile: None,
        };
        if let Ok(cache) = self.cache.read() {
            if let Some(cached) = cache.peek(full_key) {
                drop(cache);
                return Ok(frame_from_rgba(cached.width, cached.height, &cached.rgba));
            }
        }
        self.call(|reply| Msg::RenderPageFrame {
            id,
            page,
            scale,
            annotations,
            reply,
        })
    }
}

fn load<'a>(pdfium: &'a Pdfium, bytes: &[u8], password: Option<&str>) -> Result<PdfDocument<'a>> {
    load_shown(pdfium, bytes, forms::display_appearances(bytes), password)
}

fn load_shown<'a>(
    pdfium: &'a Pdfium,
    bytes: &[u8],
    shown: Option<Vec<u8>>,
    password: Option<&str>,
) -> Result<PdfDocument<'a>> {
    pdfium
        .load_pdf_from_byte_vec(shown.unwrap_or_else(|| bytes.to_vec()), password)
        .map_err(|e| match e {
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
                DomainError::PasswordRequired
            }
            e => DomainError::PdfInvalid(e.to_string()),
        })
}

/// REQ-TAB-190: rebuilds an evicted handle from its source bytes. A failed rebuild leaves the handle closed.
fn ensure<'a>(
    pdfium: &'a Pdfium,
    docs: &mut HashMap<DocId, PdfDocument<'a>>,
    sources: &Sources,
    id: DocId,
) {
    if docs.contains_key(&id) {
        return;
    }
    if let Some((bytes, password)) = sources.bytes.get(&id) {
        if let Ok(doc) = load(pdfium, bytes, password.as_deref()) {
            docs.insert(id, doc);
        }
    }
}

fn open<'a>(
    pdfium: &'a Pdfium,
    docs: &mut HashMap<DocId, PdfDocument<'a>>,
    id: DocId,
    rev: u32,
    name: &str,
    bytes: Arc<[u8]>,
    password: Option<&str>,
) -> (Result<DocInfo>, bool) {
    let probe = forms::probe(&bytes);
    let has_shown = probe.shown.is_some();
    let doc = match load_shown(pdfium, &bytes, probe.shown, password) {
        Ok(d) => d,
        Err(e) => return (Err(e), has_shown),
    };
    let all = doc.pages();
    let pages: Vec<PageSize> = match (0..all.len())
        .map(|i| {
            let r = all
                .page_size(i)
                .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
            Ok(PageSize {
                width: r.width().value,
                height: r.height().value,
            })
        })
        .collect::<Result<_>>()
    {
        Ok(p) => p,
        Err(e) => return (Err(e), has_shown),
    };
    let labels = if probe.labels {
        all.iter()
            .map(|p| p.label().unwrap_or_default().to_string())
            .collect()
    } else {
        vec![String::new(); pages.len()]
    };
    let title = doc
        .metadata()
        .get(PdfDocumentMetadataTagType::Title)
        .map(|t| t.value().to_string())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| name.to_string());
    docs.insert(id, doc);
    (
        Ok(DocInfo {
            id,
            rev,
            title,
            pages,
            labels,
            xfa: probe.xfa,
        }),
        has_shown,
    )
}

/// A destination inside the document: its 0-based page and, where pdfium reads it, the view it asks for.
fn target_view(
    dest: Option<PdfDestination<'_>>,
    action: Option<PdfAction<'_>>,
) -> Option<(u32, Option<PdfDestinationViewSettings>)> {
    let read = |d: &PdfDestination<'_>| {
        let page = d.page_index().ok().and_then(|p| u32::try_from(p).ok())?;
        Some((page, d.view_settings().ok()))
    };
    match dest {
        Some(d) => read(&d),
        None => action
            .as_ref()
            .and_then(|a| a.as_local_destination_action())
            .and_then(|l| l.destination().ok())
            .and_then(|d| read(&d)),
    }
}

/// REQ-VIW-250, REQ-VIW-285: the top-left corner a destination view asks for, as `(left, top)` in points from
/// the top-left of the displayed target page. `/XYZ` and `/FitR` name both, `/FitH` and `/FitBH` a vertical,
/// `/FitV` and `/FitBV` a horizontal, `/Fit` neither. `geometry` is only asked for when the view names a point.
fn view_point(
    view: PdfDestinationViewSettings,
    geometry: impl FnOnce() -> Option<Geometry>,
) -> (Option<f32>, Option<f32>) {
    use PdfDestinationViewSettings as V;
    let value = |p: Option<PdfPoints>| p.map(|p| p.value);
    let (x, y) = match view {
        V::SpecificCoordinatesAndZoom(x, y, _) => (value(x), value(y)),
        V::FitPageHorizontallyToWindow(y) | V::FitBoundsHorizontallyToWindow(y) => (None, value(y)),
        V::FitPageVerticallyToWindow(x) | V::FitBoundsVerticallyToWindow(x) => (value(x), None),
        V::FitPageToRectangle(r) => {
            let Some(g) = geometry() else {
                return (None, None);
            };
            let corners = [(r.left(), r.top()), (r.right(), r.bottom())]
                .map(|(x, y)| g.shown_point(Some(x.value), Some(y.value)));
            let least = |a: Option<f32>, b: Option<f32>| match (a, b) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            return (
                least(corners[0].0, corners[1].0),
                least(corners[0].1, corners[1].1),
            );
        }
        _ => return (None, None),
    };
    if x.is_none() && y.is_none() {
        return (None, None);
    }
    geometry().map_or((None, None), |g| g.shown_point(x, y))
}

/// Resolves destinations of one document to a page and a top. Each target page is loaded at most once.
struct Targets<'a, 'b> {
    pages: &'a PdfPages<'b>,
    geometry: HashMap<u32, Option<Geometry>>,
}

impl<'a, 'b> Targets<'a, 'b> {
    fn new(pages: &'a PdfPages<'b>) -> Self {
        Self {
            pages,
            geometry: HashMap::new(),
        }
    }

    /// The 0-based page and the `(left, top)` of a destination, see [`view_point`].
    fn resolve(
        &mut self,
        dest: Option<PdfDestination<'_>>,
        action: Option<PdfAction<'_>>,
    ) -> Option<(u32, Option<f32>, Option<f32>)> {
        let (page, view) = target_view(dest, action)?;
        let pages = self.pages;
        let (left, top) = view.map_or((None, None), |v| {
            view_point(v, || {
                *self.geometry.entry(page).or_insert_with(|| {
                    let p = pages.get(i32::try_from(page).ok()?).ok()?;
                    page_geometry(&p).ok()
                })
            })
        });
        Some((page, left, top))
    }
}

fn search(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    index: &mut SearchIndex,
    id: DocId,
    query: &str,
    match_case: bool,
) -> Result<Vec<SearchHit>> {
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let mut out = Vec::new();
    if query.is_empty() {
        return Ok(out);
    }
    let norm_query = normalize_text(query);
    let trimmed_query = norm_query.trim();
    let options = PdfSearchOptions::new().match_case(match_case);
    let pages = doc.pages();
    let count = usize::try_from(pages.len()).unwrap_or(0);
    let entries = index.docs.entry(id).or_insert_with(|| {
        let mut v = Vec::with_capacity(count);
        v.resize_with(count, || None);
        v
    });
    if entries.len() != count {
        entries.clear();
        entries.resize_with(count, || None);
    }
    for (page_idx, slot) in entries.iter_mut().enumerate().take(count) {
        if let Some(entry) = slot.as_ref() {
            if !page_may_match(entry, trimmed_query) {
                continue;
            }
        }
        let Ok(page) = pages.get(i32::try_from(page_idx).unwrap_or(i32::MAX)) else {
            continue;
        };
        let Ok(text) = page.text() else { continue };
        if slot.is_none() {
            let full = text.inside_rect(PdfRect::new_from_values(-1e9, -1e9, 1e9, 1e9));
            let entry = page_text_entry(&full);
            let keep = page_may_match(&entry, trimmed_query);
            *slot = Some(entry);
            if !keep {
                continue;
            }
        }
        let Ok(search) = text.search(query, &options) else {
            continue;
        };
        let mut geom: Option<Geometry> = None;
        for segments in search.iter(PdfSearchDirection::SearchForward) {
            let g = match geom.as_ref() {
                Some(g) => g,
                None => match page_geometry(&page) {
                    Ok(g) => geom.insert(g),
                    Err(_) => break,
                },
            };
            let rects = segments
                .iter()
                .map(|s| {
                    let [l, t, r, b] = shown(g, s.bounds());
                    [l, t, r - l, b - t]
                })
                .collect();
            out.push(SearchHit {
                page: u32::try_from(page_idx).unwrap_or(u32::MAX),
                rects,
            });
            if out.len() >= SEARCH_MAX_HITS {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

const OUTLINE_MAX_DEPTH: usize = 16;
const OUTLINE_MAX_NODES: usize = 5000;

fn outline(docs: &HashMap<DocId, PdfDocument<'_>>, id: DocId) -> Result<Vec<OutlineItem>> {
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let mut budget = OUTLINE_MAX_NODES;
    let mut targets = Targets::new(doc.pages());
    Ok(match doc.bookmarks().root() {
        Some(first) => outline_level(Some(first), 0, &mut budget, &mut targets),
        None => Vec::new(),
    })
}

fn outline_level(
    first: Option<PdfBookmark<'_>>,
    depth: usize,
    budget: &mut usize,
    targets: &mut Targets<'_, '_>,
) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    let mut cur = first;
    while let Some(b) = cur {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let (page, left, top) = targets
            .resolve(b.destination(), b.action())
            .map_or((None, None, None), |(p, l, t)| (Some(p), l, t));
        let children = if depth < OUTLINE_MAX_DEPTH {
            outline_level(b.first_child(), depth + 1, budget, targets)
        } else {
            Vec::new()
        };
        out.push(OutlineItem {
            title: b.title().unwrap_or_default(),
            page,
            left,
            top,
            children,
        });
        cur = b.next_sibling();
    }
    out
}

fn edit_page(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    id: DocId,
    page: u32,
    edit: PageEdit,
) -> Result<()> {
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let mut page = page_of(doc, page)?;
    let bad = |e: PdfiumError| DomainError::PdfInvalid(e.to_string());
    let turns = |r: PdfPageRenderRotation| (r.as_degrees() as i32) / 90;
    let now = turns(page.rotation().map_err(bad)?);
    let next = (now + if edit == PageEdit::RotateCw { 1 } else { 3 }) % 4;
    page.set_rotation(match next {
        0 => PdfPageRenderRotation::None,
        1 => PdfPageRenderRotation::Degrees90,
        2 => PdfPageRenderRotation::Degrees180,
        _ => PdfPageRenderRotation::Degrees270,
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn markup<'a>(
    pdfium: &'a Pdfium,
    docs: &mut HashMap<DocId, PdfDocument<'a>>,
    sources: &mut Sources,
    id: DocId,
    page: u32,
    kind: MarkupKind,
    rects: &[[f32; 4]],
    rgb: [u8; 3],
    author: &str,
) -> Result<()> {
    let bytes = {
        let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
        let bad = |e: PdfiumError| DomainError::PdfInvalid(e.to_string());
        if !matches!(
            doc.permissions().security_handler_revision(),
            Ok(PdfSecurityHandlerRevision::Unprotected)
        ) {
            return Err(DomainError::PdfInvalid("encrypted".into()));
        }
        let mut pdf_page = page_of(doc, page)?;
        let g = page_geometry(&pdf_page)?;
        let color = PdfColor::new(rgb[0], rgb[1], rgb[2], 255);
        let quad = |r: &[f32; 4]| {
            let (l, rt, top, bot) = (r[0], r[0] + r[2], r[1], r[1] + r[3]);
            let [tl, tr, bl, br] =
                [(l, top), (rt, top), (l, bot), (rt, bot)].map(|(u, v)| g.map(u, v));
            PdfQuadPoints::new_from_values(tl.0, tl.1, tr.0, tr.1, bl.0, bl.1, br.0, br.1)
        };
        let annots = pdf_page.annotations_mut();
        macro_rules! apply {
            ($a:expr) => {{
                let mut a = $a.map_err(bad)?;
                a.set_stroke_color(color).map_err(bad)?;
                a.set_fill_color(color).map_err(bad)?;
                a.set_contents("").map_err(bad)?;
                for r in rects {
                    a.attachment_points_mut()
                        .create_attachment_point_at_end(quad(r))
                        .map_err(bad)?;
                }
                if !rects.is_empty() {
                    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for q in rects {
                        l = l.min(q[0]);
                        t = t.min(q[1]);
                        r = r.max(q[0] + q[2]);
                        b = b.max(q[1] + q[3]);
                    }
                    let [x0, y0, x1, y1] = g.user_rect(l, t, r - l, b - t);
                    let _ = a.set_bounds(PdfRect::new_from_values(y0, x0, y1, x1));
                }
            }};
        }
        match kind {
            MarkupKind::Highlight => apply!(annots.create_highlight_annotation()),
            MarkupKind::Underline => apply!(annots.create_underline_annotation()),
            MarkupKind::Strikeout => apply!(annots.create_strikeout_annotation()),
        }
        doc.save_to_bytes()
            .map_err(|e| DomainError::PdfInvalid(e.to_string()))?
    };
    let stamped = annots::stamp_last(&bytes, page, author)?;
    let reloaded = load(pdfium, &stamped, None)?;
    sources.bytes.insert(id, (stamped.into(), None));
    sources.dirty.remove(&id);
    docs.insert(id, reloaded);
    Ok(())
}

fn links(docs: &HashMap<DocId, PdfDocument<'_>>, id: DocId, page: u32) -> Result<Vec<Link>> {
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let page = page_of(doc, page)?;
    let g = page_geometry(&page)?;
    let mut targets = Targets::new(doc.pages());
    let mut out = Vec::new();
    for link in page.links().iter() {
        let Ok(rect) = link.rect() else { continue };
        let action = link.action();
        let uri = action
            .as_ref()
            .and_then(|a| a.as_uri_action())
            .and_then(|u| u.uri().ok());
        let target = if let Some(uri) = uri {
            let lower = uri.to_ascii_lowercase();
            if !["http://", "https://", "mailto:"]
                .iter()
                .any(|s| lower.starts_with(s))
            {
                continue;
            }
            LinkTarget::Uri { uri }
        } else {
            match targets.resolve(link.destination(), action) {
                Some((page, left, top)) => LinkTarget::Page { page, left, top },
                None => continue,
            }
        };
        let [l, t, r, b] = shown(&g, rect);
        out.push(Link {
            x: l,
            y: t,
            width: r - l,
            height: b - t,
            target,
        });
    }
    Ok(out)
}

fn frame_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(8 + rgba.len());
    body.extend_from_slice(&width.to_le_bytes());
    body.extend_from_slice(&height.to_le_bytes());
    body.extend_from_slice(rgba);
    body
}

fn slice_tile(page: &CachedBitmap, x: u32, y: u32) -> Result<Bitmap> {
    let (Some(ox), Some(oy)) = (x.checked_mul(TILE_SIZE), y.checked_mul(TILE_SIZE)) else {
        return Err(DomainError::PageOutOfRange);
    };
    if ox >= page.width || oy >= page.height {
        return Err(DomainError::PageOutOfRange);
    }
    let w = (page.width - ox).min(TILE_SIZE);
    let h = (page.height - oy).min(TILE_SIZE);
    if ox == 0 && oy == 0 && w == page.width && h == page.height {
        return Ok(Bitmap {
            width: w,
            height: h,
            rgba: page.rgba.to_vec(),
        });
    }
    let stride = (page.width as usize) * 4;
    let row_bytes = (w as usize) * 4;
    let mut rgba = Vec::with_capacity(row_bytes * (h as usize));
    for row in 0..(h as usize) {
        let start = ((oy as usize) + row) * stride + (ox as usize) * 4;
        rgba.extend_from_slice(&page.rgba[start..start + row_bytes]);
    }
    Ok(Bitmap {
        width: w,
        height: h,
        rgba,
    })
}

fn slice_tile_frame(page: &CachedBitmap, x: u32, y: u32) -> Result<Vec<u8>> {
    let (Some(ox), Some(oy)) = (x.checked_mul(TILE_SIZE), y.checked_mul(TILE_SIZE)) else {
        return Err(DomainError::PageOutOfRange);
    };
    if ox >= page.width || oy >= page.height {
        return Err(DomainError::PageOutOfRange);
    }
    let w = (page.width - ox).min(TILE_SIZE);
    let h = (page.height - oy).min(TILE_SIZE);
    if ox == 0 && oy == 0 && w == page.width && h == page.height {
        return Ok(frame_from_rgba(w, h, &page.rgba));
    }
    let stride = (page.width as usize) * 4;
    let row_bytes = (w as usize) * 4;
    let mut frame = Vec::with_capacity(8 + row_bytes * (h as usize));
    frame.extend_from_slice(&w.to_le_bytes());
    frame.extend_from_slice(&h.to_le_bytes());
    for row in 0..(h as usize) {
        let start = ((oy as usize) + row) * stride + (ox as usize) * 4;
        frame.extend_from_slice(&page.rgba[start..start + row_bytes]);
    }
    Ok(frame)
}

fn render_full_page_into_cache(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &Arc<RwLock<RenderCache>>,
    id: DocId,
    page: u32,
    scale: f32,
    annotations: bool,
) -> Result<CachedBitmap> {
    let full_key = RenderKey {
        doc: id,
        page,
        scale_bits: scale.to_bits(),
        annotations,
        tile: None,
    };
    if let Ok(mut guard) = cache.write() {
        if let Some(hit) = guard.get(full_key) {
            return Ok(hit);
        }
    }
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let pdf_page = page_of(doc, page)?;
    let full_w = (pdf_page.width().value * scale).round().max(1.0) as u32;
    let full_h = (pdf_page.height().value * scale).round().max(1.0) as u32;
    if u64::from(full_w) * u64::from(full_h) > FULL_PAGE_CACHE_MAX_PIXELS {
        return Err(DomainError::PageOutOfRange);
    }
    let (fw, fh) = (
        i32::try_from(full_w).map_err(|_| DomainError::PageOutOfRange)?,
        i32::try_from(full_h).map_err(|_| DomainError::PageOutOfRange)?,
    );
    let config = PdfRenderConfig::new()
        .set_format(PdfBitmapFormat::BGRA)
        .set_reverse_byte_order(true)
        .render_form_data(annotations)
        .render_annotations(annotations);
    let mut bmp = PdfBitmap::empty(fw, fh, PdfBitmapFormat::BGRA)
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    pdf_page
        .render_into_bitmap_with_config(&mut bmp, &config.set_target_size(fw, fh).set_origin(0, 0))
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    let cached = CachedBitmap {
        width: full_w,
        height: full_h,
        rgba: bmp.as_rgba_bytes().into(),
    };
    if let Ok(mut guard) = cache.write() {
        guard.insert(full_key, cached.clone());
    }
    Ok(cached)
}

#[allow(clippy::too_many_arguments)]
fn render_tile_frame_inner(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &Arc<RwLock<RenderCache>>,
    id: DocId,
    page: u32,
    scale: f32,
    x: u32,
    y: u32,
    annotations: bool,
) -> Result<Vec<u8>> {
    let full_key = RenderKey {
        doc: id,
        page,
        scale_bits: scale.to_bits(),
        annotations,
        tile: None,
    };
    if let Ok(mut guard) = cache.write() {
        if let Some(cached) = guard.get(full_key) {
            return slice_tile_frame(&cached, x, y);
        }
        let tile_key = RenderKey {
            tile: Some((x, y)),
            ..full_key
        };
        if let Some(cached) = guard.get(tile_key) {
            return Ok(frame_from_rgba(cached.width, cached.height, &cached.rgba));
        }
    }
    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let pdf_page = page_of(doc, page)?;
    let full_w = (pdf_page.width().value * scale).round().max(1.0) as u32;
    let full_h = (pdf_page.height().value * scale).round().max(1.0) as u32;
    let (Some(ox), Some(oy)) = (x.checked_mul(TILE_SIZE), y.checked_mul(TILE_SIZE)) else {
        return Err(DomainError::PageOutOfRange);
    };
    if ox >= full_w || oy >= full_h {
        return Err(DomainError::PageOutOfRange);
    }
    if u64::from(full_w) * u64::from(full_h) <= FULL_PAGE_CACHE_MAX_PIXELS {
        let cached = render_full_page_into_cache(docs, cache, id, page, scale, annotations)?;
        return slice_tile_frame(&cached, x, y);
    }
    let bmp = render_direct_tile(&pdf_page, full_w, full_h, ox, oy, annotations)?;
    let cached = CachedBitmap {
        width: bmp.width,
        height: bmp.height,
        rgba: Arc::from(bmp.rgba),
    };
    if let Ok(mut guard) = cache.write() {
        guard.insert(
            RenderKey {
                tile: Some((x, y)),
                ..full_key
            },
            cached.clone(),
        );
    }
    Ok(frame_from_rgba(cached.width, cached.height, &cached.rgba))
}

fn render_direct_tile(
    pdf_page: &PdfPage<'_>,
    full_w: u32,
    full_h: u32,
    ox: u32,
    oy: u32,
    annotations: bool,
) -> Result<Bitmap> {
    let config = PdfRenderConfig::new()
        .set_format(PdfBitmapFormat::BGRA)
        .set_reverse_byte_order(true)
        .render_form_data(annotations)
        .render_annotations(annotations);
    let (w, h) = ((full_w - ox).min(TILE_SIZE), (full_h - oy).min(TILE_SIZE));
    let (tw, th, fw, fh, neg_ox, neg_oy) = (
        i32::try_from(w).map_err(|_| DomainError::PageOutOfRange)?,
        i32::try_from(h).map_err(|_| DomainError::PageOutOfRange)?,
        i32::try_from(full_w).map_err(|_| DomainError::PageOutOfRange)?,
        i32::try_from(full_h).map_err(|_| DomainError::PageOutOfRange)?,
        i32::try_from(ox)
            .ok()
            .and_then(i32::checked_neg)
            .ok_or(DomainError::PageOutOfRange)?,
        i32::try_from(oy)
            .ok()
            .and_then(i32::checked_neg)
            .ok_or(DomainError::PageOutOfRange)?,
    );
    let mut bmp = PdfBitmap::empty(tw, th, PdfBitmapFormat::BGRA)
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    pdf_page
        .render_into_bitmap_with_config(
            &mut bmp,
            &config.set_target_size(fw, fh).set_origin(neg_ox, neg_oy),
        )
        .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
    Ok(Bitmap {
        width: w,
        height: h,
        rgba: bmp.as_rgba_bytes(),
    })
}

fn render(
    docs: &HashMap<DocId, PdfDocument<'_>>,
    cache: &Arc<RwLock<RenderCache>>,
    id: DocId,
    page: u32,
    scale: f32,
    tile: Option<(u32, u32)>,
    annotations: bool,
) -> Result<Bitmap> {
    let scale_bits = scale.to_bits();
    let full_key = RenderKey {
        doc: id,
        page,
        scale_bits,
        annotations,
        tile: None,
    };
    if let Ok(mut guard) = cache.write() {
        if let Some((x, y)) = tile {
            if let Some(cached) = guard.get(full_key) {
                return slice_tile(&cached, x, y);
            }
            let tile_key = RenderKey {
                tile: Some((x, y)),
                ..full_key
            };
            if let Some(cached) = guard.get(tile_key) {
                return Ok(Bitmap {
                    width: cached.width,
                    height: cached.height,
                    rgba: cached.rgba.to_vec(),
                });
            }
        } else if let Some(cached) = guard.get(full_key) {
            return Ok(Bitmap {
                width: cached.width,
                height: cached.height,
                rgba: cached.rgba.to_vec(),
            });
        }
    }

    let doc = docs.get(&id).ok_or(DomainError::UnknownDoc)?;
    let pdf_page = page_of(doc, page)?;
    let Some((x, y)) = tile else {
        let config = PdfRenderConfig::new()
            .set_format(PdfBitmapFormat::BGRA)
            .set_reverse_byte_order(true)
            .render_form_data(annotations)
            .render_annotations(annotations);
        let bmp = pdf_page
            .render_with_config(&config.scale_page_by_factor(scale))
            .map_err(|e| DomainError::PdfInvalid(e.to_string()))?;
        return Ok(Bitmap {
            width: bmp.width() as u32,
            height: bmp.height() as u32,
            rgba: bmp.as_rgba_bytes(),
        });
    };

    let full_w = (pdf_page.width().value * scale).round().max(1.0) as u32;
    let full_h = (pdf_page.height().value * scale).round().max(1.0) as u32;
    let (Some(ox), Some(oy)) = (x.checked_mul(TILE_SIZE), y.checked_mul(TILE_SIZE)) else {
        return Err(DomainError::PageOutOfRange);
    };
    if ox >= full_w || oy >= full_h {
        return Err(DomainError::PageOutOfRange);
    }

    if u64::from(full_w) * u64::from(full_h) <= FULL_PAGE_CACHE_MAX_PIXELS {
        let cached = render_full_page_into_cache(docs, cache, id, page, scale, annotations)?;
        return slice_tile(&cached, x, y);
    }

    let out = render_direct_tile(&pdf_page, full_w, full_h, ox, oy, annotations)?;
    if let Ok(mut guard) = cache.write() {
        guard.insert(
            RenderKey {
                tile: Some((x, y)),
                ..full_key
            },
            CachedBitmap {
                width: out.width,
                height: out.height,
                rgba: out.rgba.clone().into(),
            },
        );
    }
    Ok(out)
}

impl PdfEngine for PdfiumEngine {
    fn open_with_password(
        &self,
        id: DocId,
        rev: u32,
        name: &str,
        bytes: Arc<[u8]>,
        password: Option<&str>,
    ) -> Result<DocInfo> {
        self.call(|reply| Msg::Open {
            id,
            rev,
            name: name.to_string(),
            bytes,
            password: password.map(str::to_owned),
            reply,
        })
    }
    fn render(&self, id: DocId, page: u32, scale: f32) -> Result<Bitmap> {
        self.call(|reply| Msg::Render {
            id,
            page,
            scale,
            tile: None,
            annotations: true,
            reply,
        })
    }
    fn render_tile_with(
        &self,
        id: DocId,
        page: u32,
        scale: f32,
        x: u32,
        y: u32,
        annotations: bool,
    ) -> Result<Bitmap> {
        let full_key = RenderKey {
            doc: id,
            page,
            scale_bits: scale.to_bits(),
            annotations,
            tile: None,
        };
        if let Ok(cache) = self.cache.read() {
            if let Some(cached) = cache.peek(full_key) {
                drop(cache);
                return slice_tile(&cached, x, y);
            }
            let tile_key = RenderKey {
                tile: Some((x, y)),
                ..full_key
            };
            if let Some(cached) = cache.peek(tile_key) {
                drop(cache);
                return Ok(Bitmap {
                    width: cached.width,
                    height: cached.height,
                    rgba: cached.rgba.to_vec(),
                });
            }
        }
        self.call(|reply| Msg::Render {
            id,
            page,
            scale,
            tile: Some((x, y)),
            annotations,
            reply,
        })
    }
    fn links(&self, id: DocId, page: u32) -> Result<Vec<Link>> {
        self.call(|reply| Msg::Links { id, page, reply })
    }
    fn outline(&self, id: DocId) -> Result<Vec<OutlineItem>> {
        self.call(|reply| Msg::Outline { id, reply })
    }
    fn add_markup(
        &self,
        id: DocId,
        page: u32,
        kind: MarkupKind,
        rects: &[[f32; 4]],
        rgb: [u8; 3],
        author: &str,
    ) -> Result<()> {
        self.call(|reply| Msg::Markup {
            id,
            page,
            kind,
            rects: rects.to_vec(),
            rgb,
            author: author.to_string(),
            reply,
        })
    }
    fn edit_page(&self, id: DocId, page: u32, edit: PageEdit) -> Result<()> {
        self.call(|reply| Msg::EditPage {
            id,
            page,
            edit,
            reply,
        })
    }
    fn snap_text(&self, id: DocId, page: u32, rect: [f32; 4]) -> Result<Vec<[f32; 4]>> {
        self.call(|reply| Msg::Snap {
            id,
            page,
            rect,
            reply,
        })
    }
    fn text_in(&self, id: DocId, page: u32, rect: [f32; 4]) -> Result<String> {
        self.call(|reply| Msg::Text {
            id,
            page,
            rect,
            reply,
        })
    }
    fn char_at(&self, id: DocId, page: u32, point: [f32; 2]) -> Result<Option<u32>> {
        self.call(|reply| Msg::CharAt {
            id,
            page,
            point,
            reply,
        })
    }
    fn text_span(&self, id: DocId, page: u32, start: u32, end: u32) -> Result<TextSpan> {
        self.call(|reply| Msg::Span {
            id,
            page,
            start,
            end,
            reply,
        })
    }
    fn text_words(&self, id: DocId, page: u32) -> Result<Vec<TextWord>> {
        self.call(|reply| Msg::Words { id, page, reply })
    }
    fn unit_bounds(
        &self,
        id: DocId,
        page: u32,
        index: u32,
        unit: TextUnit,
    ) -> Result<Option<[u32; 2]>> {
        self.call(|reply| Msg::Unit {
            id,
            page,
            index,
            unit,
            reply,
        })
    }
    fn save(&self, id: DocId) -> Result<Vec<u8>> {
        if let Ok(map) = self.clean_bytes.read() {
            if let Some(bytes) = map.get(&id) {
                return Ok(bytes.to_vec());
            }
        }
        self.call(|reply| Msg::Save { id, reply })
    }
    fn search(&self, id: DocId, query: &str, match_case: bool) -> Result<Vec<SearchHit>> {
        self.call(|reply| Msg::Search {
            id,
            query: query.to_owned(),
            match_case,
            reply,
        })
    }
    fn close(&self, id: DocId) {
        let _ = self.queue.push(Msg::Close { id });
    }
}

#[cfg(test)]
mod robust;
#[cfg(test)]
mod test_support;

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    /// Tile and whole-page output differ slightly because the page size is rounded to whole pixels.
    fn assert_close(a: &[u8], b: &[u8]) {
        let sum: u32 = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u32).sum();
        assert!(sum / (a.len() as u32) < 4, "mean diff too large");
    }

    /// REQ-VIW-230: pages carry their `/PageLabels` text.
    #[test]
    fn reports_page_labels() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let plain = engine
            .open(DocId(1), 0, "a.pdf", bytes.clone().into())
            .unwrap();
        assert!(plain
            .labels
            .iter()
            .all(|l| l.is_empty() || l.parse::<usize>().is_ok()));
        let mut doc = lopdf::Document::load_mem(&bytes).unwrap();
        let mut roman = lopdf::Dictionary::new();
        roman.set("S", lopdf::Object::Name(b"r".to_vec()));
        let mut arabic = lopdf::Dictionary::new();
        arabic.set("S", lopdf::Object::Name(b"D".to_vec()));
        arabic.set("P", lopdf::Object::string_literal("A-"));
        let nums = vec![
            0.into(),
            lopdf::Object::Dictionary(roman),
            1.into(),
            lopdf::Object::Dictionary(arabic),
        ];
        let mut tree = lopdf::Dictionary::new();
        tree.set("Nums", lopdf::Object::Array(nums));
        let root_id = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(root_id)
            .unwrap()
            .set("PageLabels", lopdf::Object::Dictionary(tree));
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        let info = engine.open(DocId(2), 0, "b.pdf", out.into()).unwrap();
        assert_eq!(info.labels[0], "i");
        assert_eq!(info.labels[1], "A-1");
    }

    impl PdfiumEngine {
        fn handle_open(&self, id: DocId) -> bool {
            self.call(|reply| Msg::Handle { id, reply })
                .unwrap_or(false)
        }
    }

    fn multipage_bytes() -> Arc<[u8]> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read(root.join("fixtures/multipage.pdf"))
            .unwrap()
            .into()
    }

    /// REQ-TAB-190: a background document loses its pdfium handle past the limit, and renders the same after reopening.
    #[test]
    fn evicted_document_renders_the_same_after_reopen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = multipage_bytes();
        engine.open(DocId(1), 0, "a.pdf", bytes.clone()).unwrap();
        let before = engine.render(DocId(1), 0, 1.0).unwrap();
        for id in 2..=9 {
            engine.open(DocId(id), 0, "a.pdf", bytes.clone()).unwrap();
        }
        assert!(!engine.handle_open(DocId(1)));
        assert!(engine.handle_open(DocId(9)));
        let after = engine.render(DocId(1), 0, 1.0).unwrap();
        assert!(engine.handle_open(DocId(1)));
        assert_eq!((before.width, before.height), (after.width, after.height));
        assert!(before.rgba == after.rgba, "render differs after reopen");
    }

    /// REQ-TAB-190: a document with an unsaved page rotation keeps its handle, so the rotation survives the limit.
    #[test]
    fn unsaved_rotation_keeps_its_handle_past_the_limit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = multipage_bytes();
        engine.open(DocId(1), 0, "a.pdf", bytes.clone()).unwrap();
        let plain = engine.render(DocId(1), 0, 1.0).unwrap();
        engine.edit_page(DocId(1), 0, PageEdit::RotateCw).unwrap();
        let rotated = engine.render(DocId(1), 0, 1.0).unwrap();
        assert_ne!((plain.width, plain.height), (rotated.width, rotated.height));
        for id in 2..=10 {
            engine.open(DocId(id), 0, "a.pdf", bytes.clone()).unwrap();
        }
        assert!(engine.handle_open(DocId(1)));
        assert!(!engine.handle_open(DocId(2)));
        let after = engine.render(DocId(1), 0, 1.0).unwrap();
        assert_eq!((rotated.width, rotated.height), (after.width, after.height));
        assert!(rotated.rgba == after.rgba, "rotation lost after eviction");
    }

    #[test]
    fn opens_and_renders_fixture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lib_dir = root.join("vendor/pdfium/current");
        let engine = PdfiumEngine::new(&lib_dir).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let info = engine
            .open(DocId(1), 0, "multipage.pdf", bytes.into())
            .unwrap();
        assert!(info.pages.len() > 1);
        let bmp = engine.render(DocId(1), 0, 1.0).unwrap();
        assert_eq!(bmp.rgba.len(), (bmp.width * bmp.height * 4) as usize);
        assert!(bmp.rgba.iter().any(|&b| b != 255), "page not blank");
        let tile = engine.render_tile(DocId(1), 0, 1.0, 0, 0).unwrap();
        let (w, h) = (
            tile.width.min(bmp.width) as usize,
            tile.height.min(bmp.height) as usize,
        );
        for row in 0..h {
            let (a, b) = (row * tile.width as usize * 4, row * bmp.width as usize * 4);
            assert_close(&tile.rgba[a..a + w * 4], &bmp.rgba[b..b + w * 4]);
        }
        let big = engine.render(DocId(1), 0, 3.0).unwrap();
        let t = engine.render_tile(DocId(1), 0, 3.0, 1, 1).unwrap();
        assert_eq!(t.width, (big.width - TILE_SIZE).min(TILE_SIZE));
        for row in 0..t.height as usize {
            let a = row * t.width as usize * 4;
            let b = ((TILE_SIZE as usize + row) * big.width as usize + TILE_SIZE as usize) * 4;
            assert_close(
                &t.rgba[a..a + t.width as usize * 4],
                &big.rgba[b..b + t.width as usize * 4],
            );
        }
        assert!(matches!(
            engine.render_tile(DocId(1), 0, 1.0, 99, 0),
            Err(DomainError::PageOutOfRange)
        ));
        assert!(matches!(
            engine.render(DocId(1), 999, 1.0),
            Err(DomainError::PageOutOfRange)
        ));
        assert!(matches!(
            engine.open(DocId(2), 0, "x", b"not a pdf".to_vec().into()),
            Err(DomainError::PdfInvalid(_))
        ));
    }

    /// REQ-NFR-100, REQ-NFR-110: hostile actions are inert and do not stop the engine.
    #[test]
    fn opens_document_with_javascript_and_launch_actions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/javascript-launch.pdf")).unwrap();
        let info = engine.open(DocId(7), 0, "js.pdf", bytes.into()).unwrap();
        assert_eq!(info.pages.len(), 1);
        assert!(engine.render(DocId(7), 0, 1.0).is_ok());
        assert!(engine.render_tile(DocId(7), 0, 1.0, 0, 0).is_ok());
    }

    /// REQ-NFR-80
    #[test]
    fn malformed_input_is_an_error_not_a_crash() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let mut bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        for cut in [0, 5, bytes.len() / 2, bytes.len() - 20] {
            let _ = engine.open(DocId(9), 0, "bad.pdf", bytes[..cut].to_vec().into());
        }
        let n = bytes.len();
        bytes[n / 3..n / 3 + 200].fill(0xff);
        let _ = engine.open(DocId(9), 0, "bad.pdf", bytes.into());
        let ok = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        assert!(engine.open(DocId(10), 0, "ok.pdf", ok.into()).is_ok());
    }

    /// REQ-VIW-250
    /// REQ-VIW-70: an encrypted document opens only with its user password.
    /// Covers RC4-128 (`encrypted.pdf`) and AES-256 (`encrypted-aes256.pdf`).
    #[test]
    fn encrypted_document_opens_with_the_user_password() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        for (n, name) in ["encrypted.pdf", "encrypted-aes256.pdf"].iter().enumerate() {
            let id = DocId(60 + 3 * n as u64);
            let bytes: Arc<[u8]> = std::fs::read(root.join("fixtures").join(name))
                .unwrap()
                .into();
            assert!(matches!(
                engine.open(id, 0, name, bytes.clone()),
                Err(DomainError::PasswordRequired)
            ));
            assert!(matches!(
                engine.open_with_password(DocId(id.0 + 1), 0, name, bytes.clone(), Some("wrong")),
                Err(DomainError::PasswordRequired)
            ));
            let info = engine
                .open_with_password(DocId(id.0 + 2), 0, name, bytes, Some("annowltate"))
                .unwrap();
            assert!(!info.pages.is_empty());
            assert!(engine.render(DocId(id.0 + 2), 0, 1.0).is_ok());
        }
    }

    /// REQ-VIW-70: an unlocked encrypted document saves an encrypted copy that opens with the same password.
    #[test]
    fn unlocked_encrypted_document_saves_encrypted() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let base = std::fs::read(root.join("fixtures/encrypted-aes256.pdf")).unwrap();
        engine
            .open_with_password(
                DocId(70),
                0,
                "encrypted.pdf",
                base.clone().into(),
                Some("annowltate"),
            )
            .unwrap();
        let saved = engine.save(DocId(70)).unwrap();
        let update = append_update(&base, &saved).unwrap();
        assert!(matches!(
            engine.open(DocId(71), 0, "saved.pdf", update.clone().into()),
            Err(DomainError::PasswordRequired)
        ));
        let info = engine
            .open_with_password(DocId(72), 0, "saved.pdf", update.into(), Some("annowltate"))
            .unwrap();
        assert!(!info.pages.is_empty());
    }

    /// REQ-VIW-70: lopdf-based edits refuse an encrypted file instead of writing it unencrypted.
    #[test]
    fn lopdf_edits_refuse_encrypted_files() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = std::fs::read(root.join("fixtures/encrypted-aes256.pdf")).unwrap();
        assert!(annots::add(
            &bytes,
            0,
            &Shape::Rect,
            [0.0, 0.0, 10.0, 10.0],
            [0, 0, 0],
            1.0,
            1.0,
            "x"
        )
        .is_err());
        assert!(set_metadata(&bytes, &Default::default()).is_err());
    }

    /// REQ-VIW-70: markup on an unlocked encrypted file fails without leaving a half-made annotation.
    #[test]
    fn markup_on_encrypted_file_leaves_the_page_unchanged() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/encrypted-aes256.pdf")).unwrap();
        e.open_with_password(DocId(73), 0, "e", bytes.into(), Some("annowltate"))
            .unwrap();
        let before = e.render(DocId(73), 0, 1.0).unwrap();
        let rects = [[50.0, 50.0, 200.0, 20.0]];
        assert!(e
            .add_markup(DocId(73), 0, MarkupKind::Highlight, &rects, [255, 0, 0], "")
            .is_err());
        assert!(e.render(DocId(73), 0, 1.0).unwrap().rgba == before.rgba);
    }

    /// REQ-VIW-80: a tile index from the URL that overflows is out of range, not a crash.
    #[test]
    fn overflowing_tile_index_is_out_of_range() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(74), 0, "m", bytes.into()).unwrap();
        assert!(matches!(
            e.render_tile_with(DocId(74), 0, 1.0, u32::MAX, 0, true),
            Err(DomainError::PageOutOfRange)
        ));
        assert!(e.render(DocId(74), 0, 1.0).is_ok());
    }

    /// REQ-VIW-80: an unreadable file is an error, and the other open documents keep working.
    #[test]
    fn unreadable_file_leaves_other_documents_open() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let good = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        engine
            .open(DocId(70), 0, "multipage.pdf", good.into())
            .unwrap();
        assert!(matches!(
            engine.open(DocId(71), 0, "broken.pdf", b"not a pdf".to_vec().into()),
            Err(DomainError::PdfInvalid(_))
        ));
        assert!(engine.render(DocId(70), 0, 1.0).is_ok());
    }

    #[test]
    fn extracts_internal_link() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(1), 1, "m", bytes.into()).unwrap();
        let links = e.links(DocId(1), 0).unwrap();
        assert!(links
            .iter()
            .any(|l| matches!(l.target, LinkTarget::Page { page: 2, .. }) && l.width > 0.0));
    }

    /// REQ-VIW-300
    #[test]
    fn extracts_outline_tree() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/outline.pdf")).unwrap();
        e.open(DocId(1), 1, "o", bytes.into()).unwrap();
        let o = e.outline(DocId(1)).unwrap();
        assert_eq!(o.len(), 2);
        assert_eq!((o[0].title.as_str(), o[0].page), ("Chapter 1", Some(0)));
        assert_eq!((o[1].title.as_str(), o[1].page), ("Chapter 2", Some(1)));
        assert_eq!(o[0].top, None, "a /Fit destination starts at the page top");
        assert_eq!(o[0].children.len(), 1);
        assert_eq!(o[0].children[0].page, Some(1));
        let none = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(2), 1, "m", none.into()).unwrap();
        assert!(e.outline(DocId(2)).unwrap().is_empty());
    }

    /// REQ-PGE-20, REQ-PGE-40, REQ-PGE-50, REQ-PGE-60, REQ-PGE-130
    #[test]
    fn rebuilt_documents_keep_valid_links_and_outline() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let open = |id: u64, bytes: Vec<u8>| e.open(DocId(id), 1, "x", bytes.into()).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let links_of = |id: u64| e.links(DocId(id), 0).unwrap();

        let moved = rebuild(&multi, |_| vec![0, 2, 1, 3]).unwrap();
        assert_eq!(open(20, moved).pages.len(), 4);
        assert!(links_of(20)
            .iter()
            .any(|l| matches!(l.target, LinkTarget::Page { page: 1, .. })));

        let dropped = rebuild(&multi, |_| vec![0, 1, 3]).unwrap();
        assert_eq!(open(21, dropped).pages.len(), 3);
        assert!(links_of(21)
            .iter()
            .all(|l| !matches!(l.target, LinkTarget::Page { .. })));

        let outline = std::fs::read(root.join("fixtures/outline.pdf")).unwrap();
        let cut = rebuild(&outline, |_| vec![0]).unwrap();
        open(22, cut);
        let o = e.outline(DocId(22)).unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!((o[0].title.as_str(), o[0].page), ("Chapter 1", Some(0)));
        assert!(o[0].children.is_empty());

        assert_eq!(
            open(23, rebuild(&multi, |_| vec![]).unwrap()).pages.len(),
            1
        );
        let grown = insert(&multi, 1, Some((&outline, &[]))).unwrap();
        assert_eq!(open(24, grown).pages.len(), 4 + 2);
        let blank = insert(&multi, 0, None).unwrap();
        assert_eq!(open(25, blank).pages.len(), 5);
        assert_eq!(
            open(26, rebuild(&multi, |n| moved_order(n, &[3], 0)).unwrap())
                .pages
                .len(),
            4
        );
        assert_eq!(moved_order(5, &[1, 2], 3), vec![0, 3, 4, 1, 2]);
        assert_eq!(moved_order(4, &[3], 0), vec![3, 0, 1, 2]);
        assert!(rebuild(&multi, |_| vec![0, 0]).is_err());
        assert!(rebuild(&multi, |_| vec![99]).is_err());
    }

    /// REQ-PGE-80, REQ-PGE-100
    #[test]
    fn split_and_extract_write_the_chosen_pages_and_keep_the_source() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let before = multi.clone();
        let text = |id: u64, bytes: Vec<u8>, page: u32| {
            e.open(DocId(id), 1, "x", bytes.into()).unwrap();
            e.text_in(DocId(id), page, [0.0, 0.0, 10_000.0, 10_000.0])
                .unwrap()
        };
        e.open(DocId(70), 1, "m", multi.clone().into()).unwrap();
        let page_text = |p: u32| {
            e.text_in(DocId(70), p, [0.0, 0.0, 10_000.0, 10_000.0])
                .unwrap()
        };
        let parts = split(&multi, &[vec![0, 1], vec![2, 3]]).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(page_count(&parts[0]).unwrap(), 2);
        assert_eq!(page_count(&parts[1]).unwrap(), 2);
        assert_ne!(page_text(2), page_text(3));
        assert_eq!(text(71, parts[1].clone(), 0), page_text(2));
        assert!(split(&multi, &[vec![0], vec![9]]).is_err());

        let extracted = rebuild(&multi, |_| vec![3, 1]).unwrap();
        assert_eq!(page_count(&extracted).unwrap(), 2);
        assert_eq!(text(72, extracted, 0), page_text(3));
        assert_eq!(multi, before);
        assert_eq!(page_count(&multi).unwrap(), 4);
    }

    /// REQ-VIW-320
    #[test]
    fn finds_text_on_pages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(1), 1, "m", bytes.into()).unwrap();
        let hits = e.search(DocId(1), "body text", false).unwrap();
        assert_eq!(
            hits.iter().map(|h| h.page).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert!(hits[0].rects[0][2] > 0.0);
        assert!(e.search(DocId(1), "body text", true).unwrap().is_empty());
        assert!(e.search(DocId(1), "", false).unwrap().is_empty());
    }

    /// REQ-ANN-10, REQ-ANN-30
    #[test]
    fn snaps_a_drag_rect_to_text_lines() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(9), 1, "m", bytes.into()).unwrap();
        let hit = e.search(DocId(9), "body text", false).unwrap()[0].rects[0];
        let drag = [0.0, hit[1] - 2.0, 600.0, hit[3] + 4.0];
        let lines = e.snap_text(DocId(9), 1, drag).unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0][2] > hit[2]);
        assert!(lines[0][3] < 30.0);
        assert!(e
            .snap_text(DocId(9), 1, [0.0, 700.0, 600.0, 20.0])
            .unwrap()
            .is_empty());
    }

    /// REQ-ANN-120
    #[test]
    fn lists_covered_text_and_color_of_markups() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(11), 1, "m", bytes.into()).unwrap();
        let hit = e.search(DocId(11), "body text", false).unwrap()[0].rects[0];
        e.add_markup(
            DocId(11),
            1,
            MarkupKind::Highlight,
            &[hit],
            [255, 200, 0],
            "",
        )
        .unwrap();
        let saved = e.save(DocId(11)).unwrap();
        let items = list_annotations(&saved).unwrap();
        let mark = items.iter().find(|a| a.kind == "Highlight").unwrap();
        assert_eq!(mark.color, Some([255, 200, 0]));
        let covered = mark.covered.unwrap();
        for (got, want) in covered.iter().zip(hit) {
            assert!((got - want).abs() < 0.5, "{covered:?} != {hit:?}");
        }
        assert_eq!(e.text_in(DocId(11), 1, covered).unwrap(), "Body text");
    }

    /// REQ-VIW-310
    #[test]
    fn reads_text_inside_a_region() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(10), 1, "m", bytes.into()).unwrap();
        let hit = e.search(DocId(10), "body text", false).unwrap()[0].rects[0];
        let drag = [0.0, hit[1] - 2.0, 600.0, hit[3] + 4.0];
        assert!(e
            .text_in(DocId(10), 1, drag)
            .unwrap()
            .starts_with("Body text"));
        assert_eq!(
            e.text_in(DocId(10), 1, [0.0, 700.0, 600.0, 20.0]).unwrap(),
            ""
        );
        let mid = [hit[0] + 2.0, hit[1] + hit[3] / 2.0, 0.0, 0.0];
        assert_eq!(e.text_in(DocId(10), 1, mid).unwrap(), "Body");
        assert_eq!(e.text_in(DocId(10), 1, [1.0, 1.0, 0.0, 0.0]).unwrap(), "");
    }

    /// REQ-PGE-110
    #[test]
    fn rotates_pages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let info = e.open(DocId(11), 1, "m", bytes.into()).unwrap();
        let before = info.pages[0];
        e.edit_page(DocId(11), 0, PageEdit::RotateCw).unwrap();
        let saved = e.save(DocId(11)).unwrap();
        let again = e.open(DocId(11), 2, "m", saved.into()).unwrap();
        assert_eq!(again.pages.len(), info.pages.len());
        let after = again.pages[0];
        assert_eq!((after.width, after.height), (before.height, before.width));
    }

    /// REQ-ANN-10, REQ-ANN-20
    #[test]
    fn markup_survives_save_and_changes_the_render() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(7), 1, "m", bytes.into()).unwrap();
        let before = e.render(DocId(7), 1, 1.0).unwrap();
        for kind in [
            MarkupKind::Highlight,
            MarkupKind::Underline,
            MarkupKind::Strikeout,
        ] {
            e.add_markup(
                DocId(7),
                1,
                kind,
                &[[50.0, 50.0, 200.0, 20.0]],
                [255, 235, 0],
                "",
            )
            .unwrap();
        }
        let saved = e.save(DocId(7)).unwrap();
        e.open(DocId(8), 1, "m", saved.into()).unwrap();
        let after = e.render(DocId(8), 1, 1.0).unwrap();
        assert_ne!(before.rgba, after.rgba);
        let plain = e.render_tile_with(DocId(8), 1, 1.0, 0, 0, false).unwrap();
        let full = e.render_tile_with(DocId(8), 1, 1.0, 0, 0, true).unwrap();
        assert_ne!(plain.rgba, full.rgba);
        assert!(e
            .add_markup(DocId(7), 99, MarkupKind::Highlight, &[], [0, 0, 0], "")
            .is_err());
    }

    /// REQ-ANN-270: every shape the application saves renders in a fresh pdfium without any overlay state.
    #[test]
    fn saved_shapes_render_without_the_overlay() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(60), 1, "m", bytes.clone().into()).unwrap();
        let before = e.render(DocId(60), 1, 1.0).unwrap();
        let shapes = [
            Shape::Rect,
            Shape::Ellipse,
            Shape::Line([[50.0, 50.0], [200.0, 120.0]], true),
            Shape::Ink(vec![[50.0, 50.0], [120.0, 90.0], [200.0, 60.0]]),
            Shape::Note("n".into()),
            Shape::FreeText("free".into()),
        ];
        for (i, shape) in shapes.iter().enumerate() {
            let saved = annots::add(
                &bytes,
                1,
                shape,
                [50.0, 50.0, 150.0, 70.0],
                [220, 40, 40],
                3.0,
                1.0,
                "",
            )
            .unwrap();
            e.open(DocId(61 + i as u64), 1, "m", saved.into()).unwrap();
            let after = e.render(DocId(61 + i as u64), 1, 1.0).unwrap();
            assert_ne!(before.rgba, after.rgba, "{shape:?}");
        }
    }

    /// REQ-LIV-70: a failed reload keeps the previous version.
    #[test]
    fn failed_reopen_keeps_good_version() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let engine = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let good = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let pages = engine
            .open(DocId(3), 0, "a.pdf", good.clone().into())
            .unwrap()
            .pages
            .len();
        for bad in [Vec::new(), good[..good.len() / 2].to_vec()] {
            assert!(engine.open(DocId(3), 1, "a.pdf", bad.into()).is_err());
            assert!(engine
                .render_tile(DocId(3), pages as u32 - 1, 1.0, 0, 0)
                .is_ok());
        }
    }

    /// REQ-FRM-120, REQ-FRM-130, REQ-FRM-160, REQ-FRM-170
    #[test]
    fn shapes_ink_notes_and_free_text_render() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(30), 1, "m", multi.clone().into()).unwrap();
        let before = e.render(DocId(30), 1, 1.0).unwrap();
        let shapes = [
            Shape::Rect,
            Shape::Ellipse,
            Shape::Ink(vec![[60.0, 300.0], [120.0, 340.0], [200.0, 310.0]]),
            Shape::Line([[60.0, 300.0], [200.0, 340.0]], false),
            Shape::Line([[60.0, 300.0], [200.0, 340.0]], true),
            Shape::Note("hello".into()),
            Shape::FreeText("free text".into()),
        ];
        for (k, shape) in shapes.iter().enumerate() {
            let bytes = add_annotation(
                &multi,
                1,
                shape,
                [60.0, 300.0, 140.0, 60.0],
                [200, 0, 0],
                2.0,
                1.0,
                "",
            )
            .unwrap();
            let id = 31 + k as u64;
            e.open(DocId(id), 1, "m", bytes.into()).unwrap();
            let after = e.render(DocId(id), 1, 1.0).unwrap();
            assert_ne!(before.rgba, after.rgba, "{shape:?}");
        }
        assert!(add_annotation(&multi, 99, &Shape::Rect, [0.0; 4], [0; 3], 1.0, 1.0, "").is_err());
        assert!(add_annotation(
            &multi,
            0,
            &Shape::Ink(vec![[1.0, 1.0]]),
            [0.0; 4],
            [0; 3],
            1.0,
            1.0,
            ""
        )
        .is_err());
    }

    /// REQ-ANN-100, REQ-FRM-150
    #[test]
    fn removes_the_annotation_under_the_point() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(40), 1, "m", multi.clone().into()).unwrap();
        let plain = e.render(DocId(40), 1, 1.0).unwrap();
        let with = add_annotation(
            &multi,
            1,
            &Shape::Rect,
            [60.0, 300.0, 140.0, 60.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        assert!(remove_annotation_at(&with, 1, 10.0, 10.0)
            .unwrap()
            .is_none());
        let back = remove_annotation_at(&with, 1, 100.0, 320.0)
            .unwrap()
            .unwrap();
        e.open(DocId(41), 1, "m", back.into()).unwrap();
        assert_eq!(plain.rgba, e.render(DocId(41), 1, 1.0).unwrap().rgba);
        assert!(remove_annotation_at(&multi, 0, 70.0, 70.0)
            .unwrap()
            .is_none());
    }

    /// REQ-ANN-100, REQ-ANN-120, REQ-ANN-170
    #[test]
    fn lists_deletes_and_edits_notes_by_index() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let note = add_annotation(
            &multi,
            1,
            &Shape::Note("hello".into()),
            [60.0, 300.0, 0.0, 0.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let both = add_annotation(
            &note,
            1,
            &Shape::FreeText("free text".into()),
            [60.0, 400.0, 140.0, 60.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let both = add_annotation(
            &both,
            1,
            &Shape::Rect,
            [60.0, 500.0, 140.0, 60.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let items = list_annotations(&both).unwrap();
        let kinds: Vec<(&str, u32, u32, bool)> = items
            .iter()
            .map(|a| (a.kind.as_str(), a.page, a.index, a.editable))
            .collect();
        assert_eq!(
            kinds,
            [
                ("Text", 1, 0, true),
                ("FreeText", 1, 2, true),
                ("Square", 1, 3, true)
            ]
        );
        assert_eq!(items[0].contents, "hello");
        assert!(list_annotations(&multi).unwrap().is_empty());

        let squared = set_annotation_contents(&both, 1, 3, "x").unwrap();
        assert_eq!(list_annotations(&squared).unwrap()[2].contents, "x");
        let ink = add_annotation(
            &multi,
            1,
            &Shape::Ink(vec![[60.0, 300.0], [120.0, 340.0]]),
            [60.0, 300.0, 140.0, 60.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        assert!(!list_annotations(&ink).unwrap()[0].editable);
        assert!(set_annotation_contents(&ink, 1, 0, "x").is_err());
        assert!(set_annotation_contents(&both, 1, 9, "x").is_err());
        e.open(DocId(70), 1, "m", both.clone().into()).unwrap();
        let before = e.render(DocId(70), 1, 1.0).unwrap();
        let edited = set_annotation_contents(&both, 1, 2, "changed text Ä").unwrap();
        assert_eq!(
            list_annotations(&edited).unwrap()[1].contents,
            "changed text Ä"
        );
        e.open(DocId(71), 1, "m", edited.clone().into()).unwrap();
        assert_ne!(before.rgba, e.render(DocId(71), 1, 1.0).unwrap().rgba);

        assert!(remove_annotation_index(&edited, 1, 2).is_ok());
        let less = remove_annotation_index(&edited, 1, 0).unwrap();
        let left: Vec<String> = list_annotations(&less)
            .unwrap()
            .into_iter()
            .map(|a| a.kind)
            .collect();
        assert_eq!(left, ["FreeText", "Square"]);
        assert!(remove_annotation_index(&less, 1, 7).is_err());
    }

    /// REQ-SIG-10
    #[test]
    fn places_png_images_as_stamps() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(50), 1, "m", multi.clone().into()).unwrap();
        let plain = e.render(DocId(50), 1, 1.0).unwrap();
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 2, 1);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255, 0, 0, 255, 0, 0, 255, 128])
                .unwrap();
        }
        let with = add_image(&multi, 1, [60.0, 300.0, 120.0, 60.0], &png, "").unwrap();
        e.open(DocId(51), 1, "m", with.clone().into()).unwrap();
        assert_ne!(plain.rgba, e.render(DocId(51), 1, 1.0).unwrap().rgba);
        assert!(remove_annotation_at(&with, 1, 100.0, 320.0)
            .unwrap()
            .is_some());
        assert!(add_image(&multi, 1, [0.0, 0.0, 10.0, 10.0], b"nope", "").is_err());
        assert!(add_image(&multi, 9, [0.0, 0.0, 10.0, 10.0], &png, "").is_err());
    }

    /// REQ-ANN-90
    #[test]
    fn moving_an_annotation_shifts_its_geometry() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let with = add_annotation(
            &multi,
            1,
            &Shape::Rect,
            [60.0, 300.0, 100.0, 50.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let rect_of = |b: &[u8]| {
            let d = lopdf::Document::load_mem(b).unwrap();
            let page = *d.get_pages().get(&2).unwrap();
            let annots = d
                .get_dictionary(page)
                .unwrap()
                .get(b"Annots")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let a = d
                .dereference(&annots[annots.len() - 1])
                .unwrap()
                .1
                .as_dict()
                .unwrap()
                .clone();
            a.get(b"Rect")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|o| o.as_float().ok())
                .collect::<Vec<f32>>()
        };
        let before = rect_of(&with);
        assert!(move_annotation_at(&with, 1, 5.0, 5.0, 10.0, 10.0)
            .unwrap()
            .is_none());
        let moved = move_annotation_at(&with, 1, 65.0, 305.0, 10.0, 20.0)
            .unwrap()
            .unwrap();
        let after = rect_of(&moved);
        assert!(
            (after[0] - before[0] - 10.0).abs() < 0.01,
            "{before:?} {after:?}"
        );
        assert!((before[1] - after[1] - 20.0).abs() < 0.01);
    }

    /// REQ-FRM-150, REQ-SIG-100
    #[test]
    fn resizing_keeps_the_top_left_corner() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let with = add_annotation(
            &multi,
            1,
            &Shape::Rect,
            [60.0, 300.0, 100.0, 50.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let rect_of = |b: &[u8]| {
            let d = lopdf::Document::load_mem(b).unwrap();
            let page = *d.get_pages().get(&2).unwrap();
            let annots = d
                .get_dictionary(page)
                .unwrap()
                .get(b"Annots")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let a = d
                .dereference(&annots[annots.len() - 1])
                .unwrap()
                .1
                .as_dict()
                .unwrap()
                .clone();
            a.get(b"Rect")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|o| o.as_float().ok())
                .collect::<Vec<f32>>()
        };
        let before = rect_of(&with);
        let out = resize_annotation_at(&with, 1, 65.0, 305.0, 50.0, 10.0)
            .unwrap()
            .unwrap();
        let after = rect_of(&out);
        assert!((after[0] - before[0]).abs() < 0.01);
        assert!((after[3] - before[3]).abs() < 0.01);
        assert!(((after[2] - after[0]) - (before[2] - before[0]) - 50.0).abs() < 0.01);
        assert!(((after[3] - after[1]) - (before[3] - before[1]) - 10.0).abs() < 0.01);
        assert!(resize_annotation_at(&with, 1, 5.0, 5.0, 10.0, 10.0)
            .unwrap()
            .is_none());
    }

    /// Page 2 of the multipage fixture with a non-zero MediaBox origin, a rotation and optionally an inner CropBox.
    fn rotated_fixture(rotate: i64, crop: bool) -> Vec<u8> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut doc =
            lopdf::Document::load_mem(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap())
                .unwrap();
        let page = *doc.get_pages().get(&2).unwrap();
        let d = doc.get_dictionary_mut(page).unwrap();
        d.set(
            "MediaBox",
            vec![100.into(), 50.into(), 712.into(), 842.into()],
        );
        if crop {
            d.set(
                "CropBox",
                vec![120.into(), 70.into(), 692.into(), 822.into()],
            );
        }
        d.set("Rotate", rotate);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn red_png() -> Vec<u8> {
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 1, 1);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .unwrap()
                .write_image_data(&[255, 0, 0])
                .unwrap();
        }
        png
    }

    /// Bounding box `[x0, y0, x1, y1]` of the pure red pixels in a rendered page.
    fn red_box(bmp: &annowltate_domain::Bitmap) -> [u32; 4] {
        let mut b = [u32::MAX, u32::MAX, 0, 0];
        for y in 0..bmp.height {
            for x in 0..bmp.width {
                let i = ((y * bmp.width + x) * 4) as usize;
                if bmp.rgba[i] > 200 && bmp.rgba[i + 1] < 60 && bmp.rgba[i + 2] < 60 {
                    b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
                }
            }
        }
        b
    }

    /// Displayed `[u, v, w, h]` box of the last annotation on page 2, from the top-left of the shown page.
    fn display_box_of_last(bytes: &[u8]) -> [f32; 4] {
        let d = lopdf::Document::load_mem(bytes).unwrap();
        let page = *d.get_pages().get(&2).unwrap();
        let g = geom::geometry(&d, page).unwrap();
        let list = d
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        let a = list
            .iter()
            .rev()
            .filter_map(|o| d.dereference(o).unwrap().1.as_dict().ok())
            .find(|a| a.get(b"Subtype").and_then(lopdf::Object::as_name).ok() != Some(b"Popup"))
            .unwrap()
            .clone();
        let r: Vec<f32> = a
            .get(b"Rect")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|o| o.as_float().ok())
            .collect();
        let (p, q) = (g.unmap(r[0], r[1]), g.unmap(r[2], r[3]));
        [
            p.0.min(q.0),
            p.1.min(q.1),
            (p.0 - q.0).abs(),
            (p.1 - q.1).abs(),
        ]
    }

    fn assert_display_box(bytes: &[u8], want: [f32; 4]) {
        let got = display_box_of_last(bytes);
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 0.01, "{got:?} != {want:?}");
        }
    }

    /// The multipage fixture on a MediaBox at (100, 50) with a /Rotate. Content and annotation rects are
    /// counter-turned, so each displayed page looks like the original page.
    /// The matrix `turned_fixture` draws the content of `multipage.pdf` with.
    fn turn_matrix(rotate: i64) -> [f32; 6] {
        match rotate {
            90 => [0.0, 1.0, -1.0, 0.0, 892.0, 50.0],
            180 => [-1.0, 0.0, 0.0, -1.0, 712.0, 842.0],
            270 => [0.0, -1.0, 1.0, 0.0, -80.0, 842.0],
            _ => [1.0, 0.0, 0.0, 1.0, 100.0, 50.0],
        }
    }

    /// Where a point of `multipage.pdf` lands in the user space of `turned_fixture(rotate)`.
    fn turned_point(rotate: i64) -> impl Fn(f32, f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = turn_matrix(rotate);
        move |x, y| (a * x + c * y + e, b * x + d * y + f)
    }

    fn turned_fixture(rotate: i64) -> Vec<u8> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut doc =
            lopdf::Document::load_mem(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap())
                .unwrap();
        let [a, b, c, d, e, f] = turn_matrix(rotate);
        let at = turned_point(rotate);
        for page in doc.get_pages().into_values() {
            let p = doc.get_dictionary(page).unwrap().clone();
            let contents = p.get(b"Contents").unwrap().as_reference().unwrap();
            if let Ok(lopdf::Object::Stream(s)) = doc.get_object_mut(contents) {
                let head = format!("q {a} {b} {c} {d} {e} {f} cm\n");
                let body = [head.as_bytes(), &s.content, b"\nQ"].concat();
                s.set_content(body);
            }
            for o in p
                .get(b"Annots")
                .and_then(lopdf::Object::as_array)
                .into_iter()
                .flatten()
            {
                let annot = doc.get_dictionary_mut(o.as_reference().unwrap()).unwrap();
                let r: Vec<f32> = annot
                    .get(b"Rect")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|o| o.as_float().ok())
                    .collect();
                let (p, q) = (at(r[0], r[1]), at(r[2], r[3]));
                let rect = [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)];
                annot.set("Rect", rect.iter().map(|&v| v.into()).collect::<Vec<_>>());
            }
            let d = doc.get_dictionary_mut(page).unwrap();
            d.set(
                "MediaBox",
                vec![100.into(), 50.into(), 712.into(), 842.into()],
            );
            d.set("Rotate", rotate);
        }
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    /// `turned_fixture(rotate)` with the link on the first page sent to the third page with `view`.
    fn turned_link_to(rotate: i64, view: Vec<lopdf::Object>) -> Vec<u8> {
        let mut doc = lopdf::Document::load_mem(&turned_fixture(rotate)).unwrap();
        let pages = doc.get_pages();
        let (first, third) = (pages[&1], pages[&3]);
        let annot = doc
            .get_dictionary(first)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap()[0]
            .as_reference()
            .unwrap();
        let dest: Vec<lopdf::Object> = std::iter::once(third.into()).chain(view).collect();
        doc.get_dictionary_mut(annot).unwrap().set(
            "A",
            lopdf::Object::Dictionary(dict([("S", "GoTo".into()), ("D", dest.into())])),
        );
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    /// REQ-VIW-250, REQ-VIW-285: a link to a page carries the top-left corner of its destination view,
    /// measured from the top-left of the displayed target page, also on turned pages with an offset MediaBox.
    /// `/Fit` names neither. On a page turned by 90 or 270 degrees the coordinate of `/FitH` runs across the
    /// shown page and gives its left, and that of `/FitV` gives its top.
    #[test]
    fn link_destinations_carry_the_corner_of_their_view() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let name = |n: &str| lopdf::Object::Name(n.as_bytes().to_vec());
        let num = |v: f32| lopdf::Object::Real(v);
        let near = |got: Option<f32>, want: Option<f32>, ctx: &str| match (got, want) {
            (Some(g), Some(w)) => assert!((g - w).abs() < 0.5, "{ctx}: {g} != {w}"),
            (g, w) => assert_eq!(g, w, "{ctx}"),
        };
        for (i, rotate) in [0, 90, 180, 270].into_iter().enumerate() {
            let at = turned_point(rotate);
            let upright = rotate % 180 == 0;
            // 72 pt from the left and 92 pt below the top of the shown page, and a box whose top-left corner is
            // 72 pt from the left and 142 pt below the top.
            let (x, y) = at(72.0, 700.0);
            let (p, q) = (at(72.0, 500.0), at(300.0, 650.0));
            let fit_r = [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)];
            let across = |known: bool, v: f32| known.then_some(v);
            let views = [
                (
                    vec![name("XYZ"), num(x), num(y), lopdf::Object::Null],
                    (Some(72.0), Some(92.0)),
                ),
                (
                    vec![name("FitH"), num(y)],
                    (across(!upright, 72.0), across(upright, 92.0)),
                ),
                (
                    vec![name("FitBH"), num(y)],
                    (across(!upright, 72.0), across(upright, 92.0)),
                ),
                (
                    vec![name("FitV"), num(x)],
                    (across(upright, 72.0), across(!upright, 92.0)),
                ),
                (
                    std::iter::once(name("FitR"))
                        .chain(fit_r.map(num))
                        .collect(),
                    (Some(72.0), Some(142.0)),
                ),
                (vec![name("Fit")], (None, None)),
            ];
            for (j, (view, (want_left, want_top))) in views.into_iter().enumerate() {
                let ctx = format!("rotate {rotate}, {view:?}");
                let id = DocId(330 + 10 * i as u64 + j as u64);
                e.open(id, 1, "t", turned_link_to(rotate, view).into())
                    .unwrap();
                let links = e.links(id, 0).unwrap();
                let Some(LinkTarget::Page { page, left, top }) =
                    links.first().map(|l| l.target.clone())
                else {
                    panic!("{ctx}: no internal link in {links:?}");
                };
                assert_eq!(page, 2, "{ctx}");
                near(left, want_left, &format!("{ctx}: left"));
                near(top, want_top, &format!("{ctx}: top"));
            }
        }
    }

    /// REQ-VIW-285: page words sit where the displayed page shows them, also on turned pages with an offset
    /// MediaBox.
    #[test]
    fn text_words_follow_rotated_pages_with_an_offset_origin() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let plain = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(380), 1, "p", plain.into()).unwrap();
        let want = e.text_words(DocId(380), 1).unwrap();
        let texts: Vec<&str> = want.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Page", "2", "of", "4", "Body", "text", "of", "page", "2."]
        );
        let hit = e.search(DocId(380), "body", false).unwrap()[0].rects[0];
        let [x, y, w, h] = want[4].rect;
        assert!(
            x <= hit[0] && y <= hit[1] && x + w >= hit[0] + hit[2] && y + h >= hit[1] + hit[3],
            "the word box {:?} holds the glyphs {hit:?}",
            want[4].rect
        );
        for (i, rotate) in [90, 180, 270].into_iter().enumerate() {
            let id = DocId(381 + i as u64);
            e.open(id, 1, "t", turned_fixture(rotate).into()).unwrap();
            let words = e.text_words(id, 1).unwrap();
            assert_eq!(words.len(), want.len(), "rotate {rotate}");
            for (g, w) in words.iter().zip(&want) {
                assert_eq!(g.text, w.text, "rotate {rotate}");
                assert_rect_near(&g.rect, &w.rect, &format!("rotate {rotate}: {}", w.text));
            }
        }
    }

    fn assert_rect_near(got: &[f32], want: &[f32], ctx: &str) {
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 0.5, "{ctx}: {got:?} != {want:?}");
        }
    }

    /// Dark pixels of a scale-1 render inside the `[x, y, w, h]` rect.
    fn dark_pixels(bmp: &annowltate_domain::Bitmap, r: [f32; 4]) -> usize {
        let (x0, y0) = (r[0].max(0.0) as u32, r[1].max(0.0) as u32);
        let (x1, y1) = (
            ((r[0] + r[2]) as u32).min(bmp.width),
            ((r[1] + r[3]) as u32).min(bmp.height),
        );
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| ((y * bmp.width + x) * 4) as usize))
            .filter(|&i| bmp.rgba[i] < 128 && bmp.rgba[i + 1] < 128 && bmp.rgba[i + 2] < 128)
            .count()
    }

    /// REQ-VIW-100, REQ-VIW-250, REQ-VIW-310, REQ-VIW-315, REQ-VIW-317, REQ-VIW-320: on turned pages with an
    /// offset MediaBox, search hits, selections and links sit where the displayed page shows their text.
    #[test]
    fn text_and_links_follow_rotated_pages_with_an_offset_origin() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let plain = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(300), 1, "p", plain.into()).unwrap();
        let want_hit = e.search(DocId(300), "body text", false).unwrap()[0].rects[0];
        let want_link = e.links(DocId(300), 0).unwrap()[0].clone();
        let want_span = e.text_span(DocId(300), 1, 0, u32::MAX).unwrap();
        let drag = [0.0, want_hit[1] - 2.0, 600.0, want_hit[3] + 4.0];
        let want_lines = e.snap_text(DocId(300), 1, drag).unwrap();
        assert_eq!(want_lines.len(), 1);
        for (i, rotate) in [0, 90, 180, 270].into_iter().enumerate() {
            let (id, ctx) = (DocId(301 + i as u64), format!("rotate {rotate}"));
            e.open(id, 1, "t", turned_fixture(rotate).into()).unwrap();
            let hit = e.search(id, "body text", false).unwrap()[0].rects[0];
            assert_rect_near(&hit, &want_hit, &ctx);
            let bmp = e.render(id, 1, 1.0).unwrap();
            assert!(
                dark_pixels(&bmp, hit) > 20,
                "{ctx}: no text under the hit {hit:?}"
            );
            let link = e.links(id, 0).unwrap()[0].clone();
            assert_rect_near(
                &[link.x, link.y, link.width, link.height],
                &[want_link.x, want_link.y, want_link.width, want_link.height],
                &ctx,
            );
            let span = e.text_span(id, 1, 0, u32::MAX).unwrap();
            assert_eq!(span.text, want_span.text, "{ctx}");
            assert_eq!(span.rects.len(), want_span.rects.len(), "{ctx}");
            for (g, w) in span.rects.iter().zip(&want_span.rects) {
                assert_rect_near(g, w, &ctx);
            }
            let mid = [hit[0] + 2.0, hit[1] + hit[3] / 2.0];
            let at = e.char_at(id, 1, mid).unwrap().unwrap();
            assert_eq!(
                e.text_span(id, 1, at, at + 8).unwrap().text,
                "Body text",
                "{ctx}"
            );
            let line = e.unit_bounds(id, 1, at, TextUnit::Line).unwrap().unwrap();
            assert_eq!(
                e.text_span(id, 1, line[0], line[1]).unwrap().text.trim(),
                "Body text of page 2.",
                "{ctx}"
            );
            assert_eq!(
                e.text_in(id, 1, [mid[0], mid[1], 0.0, 0.0]).unwrap(),
                "Body",
                "{ctx}"
            );
            assert!(
                e.text_in(id, 1, drag).unwrap().starts_with("Body text"),
                "{ctx}"
            );
            let lines = e.snap_text(id, 1, drag).unwrap();
            assert_eq!(lines.len(), 1, "{ctx}");
            assert_rect_near(&lines[0], &want_lines[0], &ctx);
        }
    }

    /// Bounding box `[x0, y0, x1, y1]` of the pixels that differ between two renders of one size.
    fn changed_box(a: &annowltate_domain::Bitmap, b: &annowltate_domain::Bitmap) -> [u32; 4] {
        let mut out = [u32::MAX, u32::MAX, 0, 0];
        for y in 0..a.height {
            for x in 0..a.width {
                let i = ((y * a.width + x) * 4) as usize;
                if a.rgba[i..i + 4] != b.rgba[i..i + 4] {
                    out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
                }
            }
        }
        out
    }

    /// REQ-ANN-10, REQ-ANN-120, REQ-VIW-100: a highlight made on a turned page with an offset MediaBox covers
    /// the text it was made on, in the saved file and in the render.
    #[test]
    fn markup_lands_on_its_text_on_rotated_pages_with_an_offset_origin() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        for (i, rotate) in [0, 90, 180, 270].into_iter().enumerate() {
            let (id, ctx) = (DocId(310 + 2 * i as u64), format!("rotate {rotate}"));
            e.open(id, 1, "t", turned_fixture(rotate).into()).unwrap();
            let hit = e.search(id, "body text", false).unwrap()[0].rects[0];
            let before = e.render_tile_with(id, 1, 1.0, 0, 0, true).unwrap();
            e.add_markup(id, 1, MarkupKind::Highlight, &[hit], [255, 0, 0], "")
                .unwrap();
            let saved = e.save(id).unwrap();
            let mark = list_annotations(&saved)
                .unwrap()
                .into_iter()
                .find(|a| a.kind == "Highlight")
                .unwrap();
            assert_rect_near(&mark.covered.unwrap(), &hit, &ctx);
            assert_rect_near(&mark.rect, &hit, &ctx);
            assert_eq!(
                e.text_in(id, 1, mark.covered.unwrap()).unwrap(),
                "Body text",
                "{ctx}"
            );
            let fresh = DocId(id.0 + 1);
            e.open(fresh, 1, "s", saved.into()).unwrap();
            let after = e.render_tile_with(fresh, 1, 1.0, 0, 0, true).unwrap();
            let [x0, y0, x1, y1] = changed_box(&before, &after).map(|v| v as f32);
            assert!(x0 <= x1, "{ctx}: highlight not drawn");
            assert!(
                x0 >= hit[0] - 2.0
                    && y0 >= hit[1] - 2.0
                    && x1 <= hit[0] + hit[2] + 2.0
                    && y1 <= hit[1] + hit[3] + 2.0,
                "{ctx}: drawn at {:?}, hit {hit:?}",
                [x0, y0, x1, y1]
            );
        }
    }

    /// REQ-ANN-20, REQ-VIW-100: on turned pages with an offset MediaBox, underline and squiggly run along
    /// the bottom of the displayed text and strikeout along its middle.
    #[test]
    fn line_markup_runs_along_displayed_text_on_rotated_pages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let mut id = 400;
        for rotate in [0, 90, 180, 270] {
            for sub in ["Underline", "StrikeOut", "Squiggly"] {
                let ctx = format!("rotate {rotate} {sub}");
                id += 2;
                e.open(DocId(id), 1, "t", turned_fixture(rotate).into())
                    .unwrap();
                let hit = e.search(DocId(id), "body text", false).unwrap()[0].rects[0];
                let before = e.render_tile_with(DocId(id), 1, 1.0, 0, 0, true).unwrap();
                let kind = if sub == "StrikeOut" {
                    MarkupKind::Strikeout
                } else {
                    MarkupKind::Underline
                };
                e.add_markup(DocId(id), 1, kind, &[hit], [255, 0, 0], "")
                    .unwrap();
                let mut saved = e.save(DocId(id)).unwrap();
                if sub == "Squiggly" {
                    let mut doc = lopdf::Document::load_mem(&saved).unwrap();
                    let page = doc.get_pages()[&2];
                    let annots = doc.get_dictionary(page).unwrap().get(b"Annots").unwrap();
                    let last = annots.as_array().unwrap().last().unwrap();
                    let last = last.as_reference().unwrap();
                    let d = doc.get_dictionary_mut(last).unwrap();
                    d.set("Subtype", lopdf::Object::Name(b"Squiggly".to_vec()));
                    saved.clear();
                    doc.save_to(&mut saved).unwrap();
                    saved = annots::stamp_last(&saved, 1, "").unwrap();
                }
                e.open(DocId(id + 1), 1, "s", saved.into()).unwrap();
                let after = e
                    .render_tile_with(DocId(id + 1), 1, 1.0, 0, 0, true)
                    .unwrap();
                let [x0, y0, x1, y1] = changed_box(&before, &after).map(|v| v as f32);
                assert!(x0 <= x1, "{ctx}: not drawn");
                assert!(
                    x0 >= hit[0] - 2.0
                        && y0 >= hit[1] - 2.0
                        && x1 <= hit[0] + hit[2] + 2.0
                        && y1 <= hit[1] + hit[3] + 2.0,
                    "{ctx}: drawn at {:?}, hit {hit:?}",
                    [x0, y0, x1, y1]
                );
                assert!(
                    x1 - x0 >= hit[2] * 0.9,
                    "{ctx}: line does not run along the text: {:?}, hit {hit:?}",
                    [x0, y0, x1, y1]
                );
                let (mid, h) = ((y0 + y1) / 2.0, hit[3]);
                let want = if sub == "StrikeOut" {
                    (hit[1] + 0.3 * h, hit[1] + 0.7 * h)
                } else {
                    (hit[1] + 0.7 * h, hit[1] + h + 1.0)
                };
                assert!(
                    mid >= want.0 && mid <= want.1,
                    "{ctx}: drawn at {:?}, hit {hit:?}",
                    [x0, y0, x1, y1]
                );
            }
        }
    }

    /// REQ-OCR-20, REQ-VIW-100: the OCR text layer of a turned page with an offset MediaBox runs along the
    /// displayed word box, so search finds the word where the image shows it.
    #[test]
    fn ocr_text_layer_follows_rotated_pages_with_an_offset_origin() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let scale = 2.0;
        let word = [300.0, 400.0, 120.0, 20.0];
        let words = [annowltate_domain::OcrWord {
            text: "Scanned".into(),
            rect: word.map(|v| v * scale),
        }];
        for (i, rotate) in [0, 90, 180, 270].into_iter().enumerate() {
            let (id, ctx) = (DocId(320 + i as u64), format!("rotate {rotate}"));
            let layered = add_text_layer(&turned_fixture(rotate), 1, &words, scale).unwrap();
            e.open(id, 1, "o", layered.into()).unwrap();
            let hit = e.search(id, "scanned", false).unwrap()[0].rects[0];
            assert!(
                hit[2] > 3.0 * hit[3],
                "{ctx}: text does not run along the line: {hit:?}"
            );
            assert!((hit[0] - word[0]).abs() < 2.0, "{ctx}: {hit:?}");
            assert!(
                hit[1] >= word[1] - 2.0 && hit[1] + hit[3] <= word[1] + word[3] + 2.0,
                "{ctx}: {hit:?} outside {word:?}"
            );
        }
    }

    /// REQ-VIW-100, REQ-SIG-10
    #[test]
    fn images_land_where_they_are_drawn_on_rotated_pages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let png = red_png();
        let rect = [60.0, 300.0, 60.0, 60.0];
        for (i, (rotate, crop)) in [
            (0, false),
            (90, false),
            (180, false),
            (270, false),
            (90, true),
            (270, true),
        ]
        .into_iter()
        .enumerate()
        {
            let base = rotated_fixture(rotate, crop);
            let stamped = add_image(&base, 1, rect, &png, "").unwrap();
            let embedded = embed_image(&base, 1, rect, &png).unwrap();
            for (k, bytes) in [stamped, embedded].into_iter().enumerate() {
                let id = DocId(100 + 2 * i as u64 + k as u64);
                e.open(id, 1, "r.pdf", bytes.into()).unwrap();
                let bmp = e.render(id, 1, 1.0).unwrap();
                assert_eq!(
                    red_box(&bmp),
                    [60, 300, 119, 359],
                    "rotate {rotate} crop {crop} variant {k}"
                );
            }
        }
    }

    /// REQ-VIW-100, REQ-ANN-90, REQ-FRM-150, REQ-SIG-100
    #[test]
    fn annotation_boxes_follow_the_displayed_page_on_rotated_pages() {
        for rotate in [0, 90, 180, 270] {
            for crop in [false, true] {
                let base = rotated_fixture(rotate, crop);
                let rect = add_annotation(
                    &base,
                    1,
                    &Shape::Rect,
                    [60.0, 300.0, 100.0, 50.0],
                    [200, 0, 0],
                    2.0,
                    1.0,
                    "",
                )
                .unwrap();
                assert_display_box(&rect, [58.0, 298.0, 104.0, 54.0]);
                let note = add_annotation(
                    &base,
                    1,
                    &Shape::Note("n".into()),
                    [60.0, 300.0, 0.0, 0.0],
                    [0, 0, 0],
                    1.0,
                    1.0,
                    "",
                )
                .unwrap();
                assert_display_box(&note, [60.0, 300.0, 24.0, 24.0]);
                let text = add_annotation(
                    &base,
                    1,
                    &Shape::FreeText("hi".into()),
                    [60.0, 300.0, 100.0, 40.0],
                    [0, 0, 0],
                    1.0,
                    1.0,
                    "",
                )
                .unwrap();
                assert_display_box(&text, [60.0, 300.0, 100.0, 40.0]);
                let moved = move_annotation_at(&rect, 1, 110.0, 325.0, 10.0, 20.0)
                    .unwrap()
                    .unwrap();
                assert_display_box(&moved, [68.0, 318.0, 104.0, 54.0]);
                let resized = resize_annotation_at(&rect, 1, 110.0, 325.0, 50.0, 10.0)
                    .unwrap()
                    .unwrap();
                assert_display_box(&resized, [58.0, 298.0, 154.0, 64.0]);
            }
        }
    }

    /// REQ-VIW-100, REQ-FRM-150
    #[test]
    fn freetext_moves_and_resizes_where_it_is_drawn_on_rotated_pages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let add_at = |base: &[u8], rect: [f32; 4]| {
            add_annotation(
                base,
                1,
                &Shape::FreeText("hi".into()),
                rect,
                [200, 0, 0],
                1.0,
                1.0,
                "",
            )
            .unwrap()
        };
        let mut id = 2000;
        for rotate in [0, 90, 180, 270] {
            for crop in [false, true] {
                let ctx = format!("rotate {rotate} crop {crop}");
                let base = rotated_fixture(rotate, crop);
                let text = add_at(&base, [60.0, 300.0, 100.0, 40.0]);
                assert_display_box(&text, [60.0, 300.0, 100.0, 40.0]);
                let before = rendered_red(&e, &mut id, &text);
                assert!(before[0] < before[2], "{ctx}: nothing rendered");

                let moved = move_annotation_at(&text, 1, 110.0, 325.0, 10.0, 20.0)
                    .unwrap()
                    .unwrap();
                assert_display_box(&moved, [70.0, 320.0, 100.0, 40.0]);
                assert_near(
                    rendered_red(&e, &mut id, &moved),
                    rendered_red(&e, &mut id, &add_at(&base, [70.0, 320.0, 100.0, 40.0])),
                    &format!("moved {ctx}"),
                );

                let resized = resize_annotation_at(&text, 1, 110.0, 325.0, 50.0, 10.0)
                    .unwrap()
                    .unwrap();
                assert_display_box(&resized, [60.0, 300.0, 150.0, 50.0]);
                let after = rendered_red(&e, &mut id, &resized);
                assert!(after[0] < after[2], "resized {ctx}: nothing rendered");
            }
        }
    }

    fn rendered_red(e: &PdfiumEngine, id: &mut u64, bytes: &[u8]) -> [u32; 4] {
        *id += 1;
        e.open(DocId(*id), 1, "s.pdf", bytes.to_vec().into())
            .unwrap();
        red_box(&e.render(DocId(*id), 1, 1.0).unwrap())
    }

    /// `/Rect` and the `/BBox` of the normal appearance of the last annotation on page 2.
    fn rect_and_bbox_of_last(bytes: &[u8]) -> ([f32; 4], [f32; 4]) {
        let d = lopdf::Document::load_mem(bytes).unwrap();
        let page = *d.get_pages().get(&2).unwrap();
        let list = d
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        let a = list
            .iter()
            .rev()
            .filter_map(|o| d.dereference(o).unwrap().1.as_dict().ok())
            .find(|a| a.get(b"Subtype").and_then(lopdf::Object::as_name).ok() != Some(b"Popup"))
            .unwrap()
            .clone();
        let four = |o: &lopdf::Object| -> [f32; 4] {
            let v: Vec<f32> = o
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|o| o.as_float().ok())
                .collect();
            [v[0], v[1], v[2], v[3]]
        };
        let n = a.get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap();
        let (_, lopdf::Object::Stream(st)) = d.dereference(n).unwrap() else {
            panic!("no appearance stream");
        };
        (
            four(a.get(b"Rect").unwrap()),
            four(st.dict.get(b"BBox").unwrap()),
        )
    }

    fn assert_ap_fits_rect(bytes: &[u8], ctx: &str) {
        let (rect, bbox) = rect_and_bbox_of_last(bytes);
        for (r, b) in rect.iter().zip(bbox) {
            assert!((r - b).abs() < 0.01, "{ctx}: rect {rect:?} bbox {bbox:?}");
        }
    }

    fn assert_near(got: [u32; 4], want: [u32; 4], ctx: &str) {
        for (g, w) in got.iter().zip(want) {
            assert!(g.abs_diff(w) <= 1, "{ctx}: rendered {got:?} != {want:?}");
        }
    }

    /// The shape after `move_at` by `(10, 20)`, or the shape after `resize_at` by `(50, 10)` with the top-left kept.
    fn shifted(s: &Shape) -> Shape {
        let m = |q: [f32; 2]| [q[0] + 10.0, q[1] + 20.0];
        match s {
            Shape::Ink(p) => Shape::Ink(p.iter().map(|&q| m(q)).collect()),
            Shape::Line(e, a) => Shape::Line(e.map(m), *a),
            other => other.clone(),
        }
    }

    fn scaled(s: &Shape) -> Shape {
        let margin = if matches!(s, Shape::Line(_, true)) {
            14.0
        } else {
            2.0
        };
        let (w, h) = (140.0 + 2.0 * margin, 40.0 + 2.0 * margin);
        let (x0, y0) = (60.0 - margin, 300.0 - margin);
        let f = |q: [f32; 2]| {
            [
                x0 + (q[0] - x0) * (w + 50.0) / w,
                y0 + (q[1] - y0) * (h + 10.0) / h,
            ]
        };
        match s {
            Shape::Ink(p) => Shape::Ink(p.iter().map(|&q| f(q)).collect()),
            Shape::Line(e, a) => Shape::Line(e.map(f), *a),
            other => other.clone(),
        }
    }

    /// REQ-VIW-100, REQ-ANN-90, REQ-ANN-50
    #[test]
    fn ellipses_lines_and_ink_move_and_resize_where_they_are_drawn() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let line = [[60.0, 300.0], [200.0, 340.0]];
        let shapes = [
            Shape::Ellipse,
            Shape::Ink(vec![[60.0, 300.0], [120.0, 340.0], [200.0, 310.0]]),
            Shape::Line(line, false),
            Shape::Line(line, true),
        ];
        let add_at = |base: &[u8], s: &Shape, rect: [f32; 4]| {
            add_annotation(base, 1, s, rect, [200, 0, 0], 2.0, 1.0, "").unwrap()
        };
        let mut id = 1000;
        for (rotate, crop) in [
            (0, false),
            (90, false),
            (180, false),
            (270, false),
            (90, true),
            (270, true),
        ] {
            let base = rotated_fixture(rotate, crop);
            for shape in &shapes {
                let ctx = format!("{shape:?} rotate {rotate} crop {crop}");
                let added = add_at(&base, shape, [60.0, 300.0, 140.0, 60.0]);
                let before = rendered_red(&e, &mut id, &added);
                assert!(before[0] < before[2], "{ctx}: nothing rendered");

                let moved = move_annotation_at(&added, 1, 65.0, 305.0, 10.0, 20.0)
                    .unwrap()
                    .unwrap();
                assert_ap_fits_rect(&moved, &ctx);
                let fresh = add_at(&base, &shifted(shape), [70.0, 320.0, 140.0, 60.0]);
                assert_near(
                    rendered_red(&e, &mut id, &moved),
                    rendered_red(&e, &mut id, &fresh),
                    &format!("moved {ctx}"),
                );

                let resized = resize_annotation_at(&added, 1, 65.0, 305.0, 50.0, 10.0)
                    .unwrap()
                    .unwrap();
                assert_ap_fits_rect(&resized, &ctx);
                let fresh = add_at(&base, &scaled(shape), [60.0, 300.0, 190.0, 70.0]);
                assert_near(
                    rendered_red(&e, &mut id, &resized),
                    rendered_red(&e, &mut id, &fresh),
                    &format!("resized {ctx}"),
                );
            }
        }
    }

    /// REQ-ANN-50, REQ-FRM-140
    #[test]
    fn restyling_sets_color_width_opacity_and_appearance() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let with = add_annotation(
            &multi,
            1,
            &Shape::Rect,
            [60.0, 300.0, 100.0, 50.0],
            [200, 0, 0],
            2.0,
            1.0,
            "",
        )
        .unwrap();
        let last = |b: &[u8]| {
            let d = lopdf::Document::load_mem(b).unwrap();
            let page = *d.get_pages().get(&2).unwrap();
            let annots = d
                .get_dictionary(page)
                .unwrap()
                .get(b"Annots")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            d.dereference(&annots[annots.len() - 1])
                .unwrap()
                .1
                .as_dict()
                .unwrap()
                .clone()
        };
        let rect = |a: &lopdf::Dictionary| {
            a.get(b"Rect")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|o| o.as_float().ok())
                .collect::<Vec<f32>>()
        };
        let before = rect(&last(&with));
        assert!(
            restyle_annotation_at(&with, 1, 5.0, 5.0, None, None, 4.0, 0.5, None, None)
                .unwrap()
                .is_none()
        );
        let out = restyle_annotation_at(
            &with,
            1,
            65.0,
            305.0,
            Some([0, 0, 255]),
            None,
            4.0,
            0.5,
            None,
            None,
        )
        .unwrap()
        .unwrap();
        let a = last(&out);
        let color: Vec<f32> = a
            .get(b"C")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|o| o.as_float().ok())
            .collect();
        assert_eq!(color, vec![0.0, 0.0, 1.0]);
        assert!((a.get(b"CA").unwrap().as_float().unwrap() - 0.5).abs() < 1e-6);
        assert!(
            (a.get(b"BS")
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"W")
                .unwrap()
                .as_float()
                .unwrap()
                - 4.0)
                .abs()
                < 1e-6
        );
        let after = rect(&a);
        assert!(((after[2] - after[0]) - (before[2] - before[0]) - 4.0).abs() < 0.01);
        let ap = a.get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap();
        let ap = lopdf::Document::load_mem(&out)
            .unwrap()
            .dereference(ap)
            .unwrap()
            .1
            .as_stream()
            .unwrap()
            .content
            .clone();
        let ap = String::from_utf8(ap).unwrap();
        assert!(ap.starts_with("/GS gs"), "{ap}");
        assert!(ap.contains("0 0 1 RG 4 w"), "{ap}");
    }

    /// REQ-SIG-130
    #[test]
    fn detects_a_digital_signature_dictionary() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plain = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        assert!(!has_digital_signature(&plain).unwrap());
        let mut doc = lopdf::Document::load_mem(&plain).unwrap();
        let mut sig = lopdf::Dictionary::new();
        sig.set("Type", lopdf::Object::Name(b"Sig".to_vec()));
        sig.set(
            "ByteRange",
            lopdf::Object::Array(vec![0.into(), 10.into(), 20.into(), 30.into()]),
        );
        sig.set(
            "Contents",
            lopdf::Object::String(vec![0; 8], lopdf::StringFormat::Hexadecimal),
        );
        doc.add_object(lopdf::Object::Dictionary(sig));
        let mut signed = Vec::new();
        doc.save_to(&mut signed).unwrap();
        assert!(has_digital_signature(&signed).unwrap());
    }

    /// Appends a signature revision whose ByteRange covers everything except the /Contents hex string.
    fn signed_fixture(plain: &[u8]) -> Vec<u8> {
        let mut inc = lopdf::IncrementalDocument::load_from(plain).unwrap();
        let id = inc.new_document.add_object(lopdf::Object::Null);
        let mut range = [0i64; 4];
        loop {
            let mut sig = lopdf::Dictionary::new();
            sig.set("Type", lopdf::Object::Name(b"Sig".to_vec()));
            sig.set(
                "ByteRange",
                lopdf::Object::Array(range.iter().map(|&n| n.into()).collect()),
            );
            sig.set(
                "Contents",
                lopdf::Object::String(vec![0; 8], lopdf::StringFormat::Hexadecimal),
            );
            inc.new_document.set_object(id, sig);
            let mut out = Vec::new();
            inc.save_to(&mut out).unwrap();
            let key = out.windows(9).position(|w| w == b"/Contents").unwrap();
            let start = key + out[key..].iter().position(|&b| b == b'<').unwrap();
            let end = start + out[start..].iter().position(|&b| b == b'>').unwrap() + 1;
            let next = [0, start as i64, end as i64, (out.len() - end) as i64];
            if next == range {
                return out;
            }
            range = next;
        }
    }

    fn assert_signed_ranges_unchanged(signed: &[u8], saved: &[u8]) {
        assert!(saved.starts_with(signed));
        let at = signed.windows(10).position(|w| w == b"/ByteRange").unwrap();
        let open = at + signed[at..].iter().position(|&b| b == b'[').unwrap();
        let close = open + signed[open..].iter().position(|&b| b == b']').unwrap();
        let r: Vec<usize> = std::str::from_utf8(&signed[open + 1..close])
            .unwrap()
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(&saved[..r[1]], &signed[..r[1]]);
        assert_eq!(&saved[r[2]..r[2] + r[3]], &signed[r[2]..r[2] + r[3]]);
    }

    /// REQ-SIG-130
    #[test]
    fn save_keeps_the_signed_byte_range_as_a_prefix() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plain = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let signed = signed_fixture(&plain);
        assert!(has_digital_signature(&signed).unwrap());
        let edited = set_metadata(
            &signed,
            &[
                "Changed".into(),
                String::new(),
                String::new(),
                String::new(),
            ],
        )
        .unwrap();
        let saved = append_update(&signed, &edited).unwrap();
        assert_signed_ranges_unchanged(&signed, &saved);
        assert_eq!(metadata(&saved).unwrap()[0], "Changed");
        assert_eq!(append_update(&plain, &edited).unwrap(), edited);
    }

    /// REQ-SIG-130
    #[test]
    fn deleted_pages_are_freed_in_the_signature_update() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plain = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let signed = signed_fixture(&plain);
        let before = lopdf::Document::load_mem(&signed).unwrap();
        let count = before.get_pages().len() as u32;
        let edited = rebuild(&signed, |n| (0..n - 1).collect()).unwrap();
        let saved = append_update(&signed, &edited).unwrap();
        assert_signed_ranges_unchanged(&signed, &saved);
        assert!(has_digital_signature(&saved).unwrap());
        let after = lopdf::Document::load_mem(&saved).unwrap();
        assert_eq!(after.get_pages().len() as u32, count - 1);
        let edited = lopdf::Document::load_mem(&edited).unwrap();
        let freed: Vec<_> = before
            .objects
            .keys()
            .filter(|id| !edited.objects.contains_key(id))
            .collect();
        assert!(!freed.is_empty());
        let update = String::from_utf8_lossy(&saved[signed.len()..]).into_owned();
        for id in freed {
            assert!(
                update.contains(&format!("\n{} 1\n0000000000 00001 f \n", id.0)),
                "{id:?} not freed"
            );
        }
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        e.open(DocId(63), 1, "s", saved.into()).unwrap();
    }

    /// REQ-SIG-130
    #[test]
    fn pdfium_save_of_a_signed_document_keeps_the_signed_ranges() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let plain = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let signed = signed_fixture(&plain);
        e.open(DocId(60), 1, "s", signed.clone().into()).unwrap();
        let edited = e.save(DocId(60)).unwrap();
        let saved = append_update(&signed, &edited).unwrap();
        assert_signed_ranges_unchanged(&signed, &saved);
        assert!(has_digital_signature(&saved).unwrap());
        let pages = |b: &[u8]| lopdf::Document::load_mem(b).unwrap().get_pages().len();
        assert_eq!(pages(&saved), pages(&plain));
    }

    /// REQ-SIG-110
    #[test]
    fn embedded_signature_is_page_content_and_not_removable() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(52), 1, "m", multi.clone().into()).unwrap();
        let plain = e.render(DocId(52), 1, 1.0).unwrap();
        let mut png = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png, 1, 1);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .unwrap()
                .write_image_data(&[255, 0, 0])
                .unwrap();
        }
        let once = embed_image(&multi, 1, [60.0, 300.0, 120.0, 60.0], &png).unwrap();
        let twice = embed_image(&once, 1, [200.0, 100.0, 50.0, 50.0], &png).unwrap();
        e.open(DocId(53), 1, "m", twice.clone().into()).unwrap();
        assert_ne!(plain.rgba, e.render(DocId(53), 1, 1.0).unwrap().rgba);
        assert!(remove_annotation_at(&twice, 1, 100.0, 320.0)
            .unwrap()
            .is_none());
        e.open(DocId(54), 0, "m", twice.into()).unwrap();
        assert_eq!(
            e.render(DocId(52), 0, 1.0).unwrap().rgba,
            e.render(DocId(54), 0, 1.0).unwrap().rgba
        );
    }

    /// REQ-OCR-10, REQ-OCR-20, REQ-OCR-30
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn ocr_adds_an_invisible_text_layer_to_a_scanned_page() {
        use annowltate_domain::Ocr;
        let Some(dir) = std::env::var_os("ANNOWLTATE_OCR_DIR") else {
            eprintln!("ANNOWLTATE_OCR_DIR not set, test skipped");
            return;
        };
        let Ok(t) = annowltate_ocr::TesseractCli::installed(Path::new(&dir)) else {
            eprintln!("OCR engine not installed in ANNOWLTATE_OCR_DIR, test skipped");
            return;
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(60), 1, "m", multi.clone().into()).unwrap();
        let original = e
            .text_in(DocId(60), 0, [0.0, 0.0, 10_000.0, 10_000.0])
            .unwrap();
        let scale = 300.0 / 72.0;
        let bmp = e.render(DocId(60), 0, scale).unwrap();
        let scanned = flatten_page(&multi, 0, &bmp.rgba, bmp.width, bmp.height, scale).unwrap();
        e.open(DocId(61), 1, "s", scanned.clone().into()).unwrap();
        assert!(e
            .text_in(DocId(61), 0, [0.0, 0.0, 10_000.0, 10_000.0])
            .unwrap()
            .trim()
            .is_empty());
        let words = t.recognize(&bmp, &["eng".into()]).unwrap();
        assert!(!words.is_empty());
        let layered = add_text_layer(&scanned, 0, &words, scale).unwrap();
        e.open(DocId(62), 1, "o", layered.into()).unwrap();
        let found = e
            .text_in(DocId(62), 0, [0.0, 0.0, 10_000.0, 10_000.0])
            .unwrap();
        let first = words[0].text.clone();
        assert!(
            found.contains(&first),
            "{found:?} lacks {first:?} (original {original:?})"
        );
        assert_eq!(
            e.render(DocId(61), 0, 1.0).unwrap().rgba,
            e.render(DocId(62), 0, 1.0).unwrap().rgba
        );
    }

    /// REQ-MET-10, REQ-MET-40
    #[test]
    fn metadata_round_trips_with_unicode() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let v = [
            "Größe".to_string(),
            "A".to_string(),
            String::new(),
            "x, y".to_string(),
        ];
        let out = set_metadata(&multi, &v).unwrap();
        assert_eq!(metadata(&out).unwrap(), v);
        let cleared = set_metadata(&out, &Default::default()).unwrap();
        assert_eq!(metadata(&cleared).unwrap(), <[String; 4]>::default());
        assert_eq!(page_count(&out).unwrap(), 4);
    }

    fn form_fixture(multi: &[u8]) -> Vec<u8> {
        use lopdf::{dictionary, Document, Object};
        let mut doc = Document::load_mem(multi).unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let on = doc.add_object(lopdf::Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 20.into(), 20.into()] }, b"0 0 20 20 re f".to_vec()));
        let off = doc.add_object(lopdf::Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 20.into(), 20.into()] }, Vec::new()));
        let text = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal("name"), "F" => 4, "Rect" => vec![50.into(), 600.into(), 250.into(), 620.into()] });
        let check = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Btn", "T" => Object::string_literal("ok"), "F" => 4, "AS" => "Off", "Rect" => vec![50.into(), 500.into(), 70.into(), 520.into()], "AP" => dictionary! { "N" => dictionary! { "Yes" => on, "Off" => off } } });
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Annots", vec![text.into(), check.into()]);
        let form = doc.add_object(dictionary! { "Fields" => vec![text.into(), check.into()] });
        let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(root).unwrap().set("AcroForm", form);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    /// REQ-FRM-50
    #[test]
    fn changed_text_field_gets_value_and_normal_appearance() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = form_fixture(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap());
        let f = form_fields(&bytes, 0).unwrap();
        let filled = set_form_field(&bytes, f[0].id, "Zoe").unwrap();
        let doc = lopdf::Document::load_mem(&filled).unwrap();
        let w = doc.get_dictionary((f[0].id, 0)).unwrap();
        assert_eq!(w.get(b"V").unwrap().as_str().unwrap(), b"Zoe");
        let n = w.get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap();
        let ap = doc.dereference(n).unwrap().1.as_stream().unwrap();
        let content = String::from_utf8(ap.decompressed_content().unwrap()).unwrap();
        assert!(content.contains("(Zoe) Tj"));
    }

    fn fixture(name: &str) -> Vec<u8> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read(root.join("fixtures").join(name)).unwrap()
    }

    fn field_id(bytes: &[u8], name: &str) -> u32 {
        form_fields(bytes, 0)
            .unwrap()
            .into_iter()
            .find(|f| f.name == name)
            .unwrap()
            .id
    }

    fn normal_appearance(bytes: &[u8], id: u32) -> Option<String> {
        let doc = lopdf::Document::load_mem(bytes).unwrap();
        let n = doc
            .get_dictionary((id, 0))
            .ok()?
            .get(b"AP")
            .ok()?
            .as_dict()
            .ok()?
            .get(b"N")
            .ok()?;
        let s = doc.dereference(n).ok()?.1.as_stream().ok()?;
        String::from_utf8(s.decompressed_content().ok()?).ok()
    }

    fn need_appearances(bytes: &[u8]) -> Option<bool> {
        let doc = lopdf::Document::load_mem(bytes).unwrap();
        let root = doc.trailer.get(b"Root").ok()?.as_reference().ok()?;
        let form = doc.get_dictionary(root).ok()?.get(b"AcroForm").ok()?;
        let form = doc.dereference(form).ok()?.1.as_dict().ok()?;
        form.get(b"NeedAppearances").ok()?.as_bool().ok()
    }

    /// REQ-FRM-60
    #[test]
    fn xfa_entry_is_reported_in_doc_info() {
        assert!(forms::probe(&fixture("xfa-stub.pdf")).xfa);
        assert!(!forms::probe(&fixture("acroform.pdf")).xfa);
        assert!(!forms::probe(&fixture("multipage.pdf")).xfa);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        assert!(
            e.open(DocId(90), 1, "xfa", fixture("xfa-stub.pdf").into())
                .unwrap()
                .xfa
        );
        assert!(
            !e.open(DocId(91), 1, "plain", fixture("acroform.pdf").into())
                .unwrap()
                .xfa
        );
    }

    /// REQ-FRM-190
    #[test]
    fn need_appearances_builds_text_appearances_on_load_and_save() {
        let bytes = fixture("acroform-needappearances.pdf");
        let name = field_id(&bytes, "name");
        assert_eq!(normal_appearance(&bytes, name), None);
        let shown = forms::display_appearances(&bytes).unwrap();
        assert!(normal_appearance(&shown, name)
            .unwrap()
            .contains("(Prefilled) Tj"));
        let remarks = field_id(&bytes, "remarks");
        let saved = set_form_field(&bytes, remarks, "New").unwrap();
        assert!(normal_appearance(&saved, remarks)
            .unwrap()
            .contains("(New) Tj"));
        assert!(normal_appearance(&saved, name)
            .unwrap()
            .contains("(Prefilled) Tj"));
    }

    /// REQ-FRM-190
    #[test]
    fn need_appearances_builds_button_appearances_and_toggles_them() {
        let bytes = fixture("acroform-buttons-needappearances.pdf");
        let shown = forms::display_appearances(&bytes).unwrap();
        let doc = lopdf::Document::load_mem(&shown).unwrap();
        let ap_states = |id: u32| {
            doc.get_dictionary((id, 0))
                .unwrap()
                .get(b"AP")
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"N")
                .unwrap()
                .as_dict()
                .unwrap()
                .iter()
                .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
                .collect::<Vec<_>>()
        };
        let mut states = ap_states(field_id(&bytes, "agree"));
        states.sort();
        assert_eq!(states, ["Off", "Yes"]);
        let push = doc
            .objects
            .iter()
            .filter(|(_, o)| o.as_dict().is_ok_and(|d| d.get(b"MK").is_ok()))
            .find_map(|(id, _)| {
                let ap = doc
                    .get_dictionary(*id)
                    .ok()?
                    .get(b"AP")
                    .ok()?
                    .as_dict()
                    .ok()?;
                let n = doc
                    .dereference(ap.get(b"N").ok()?)
                    .ok()?
                    .1
                    .as_stream()
                    .ok()?;
                String::from_utf8(n.decompressed_content().ok()?).ok()
            });
        assert!(push.unwrap().contains("(Send) Tj"));

        let agree = field_id(&bytes, "agree");
        let checked = set_form_field(&bytes, agree, "1").unwrap();
        let agree_field = |out: &[u8]| {
            form_fields(out, 0)
                .unwrap()
                .into_iter()
                .find(|f| f.name == "agree")
                .unwrap()
        };
        assert!(agree_field(&checked).checked);
        assert_eq!(need_appearances(&checked), None);
        assert!(!agree_field(&set_form_field(&checked, agree, "").unwrap()).checked);
    }

    /// REQ-FRM-190
    #[test]
    fn radio_group_without_appearances_selects_one_button() {
        let bytes = fixture("acroform-buttons-needappearances.pdf");
        let radios: Vec<u32> = form_fields(&bytes, 0)
            .unwrap()
            .into_iter()
            .filter(|f| f.name == "color")
            .map(|f| f.id)
            .collect();
        assert_eq!(radios.len(), 2);
        let checked = |out: &[u8], id: u32| {
            form_fields(out, 0)
                .unwrap()
                .into_iter()
                .find(|f| f.id == id)
                .unwrap()
                .checked
        };
        let first = set_form_field(&bytes, radios[0], "1").unwrap();
        assert!(checked(&first, radios[0]) && !checked(&first, radios[1]));
        let second = set_form_field(&first, radios[1], "1").unwrap();
        assert!(!checked(&second, radios[0]) && checked(&second, radios[1]));
    }

    /// REQ-FRM-200
    #[test]
    fn save_clears_need_appearances() {
        let bytes = fixture("acroform-needappearances.pdf");
        assert_eq!(need_appearances(&bytes), Some(true));
        let saved = set_form_field(&bytes, field_id(&bytes, "name"), "Zoe").unwrap();
        assert_eq!(need_appearances(&saved), None);
        let reset = reset_form(&bytes).unwrap();
        assert_eq!(need_appearances(&reset), None);
        assert_eq!(need_appearances(&fixture("acroform.pdf")), None);
    }

    /// REQ-FRM-50, REQ-FRM-20
    #[test]
    fn checked_box_gets_value_and_on_state() {
        let bytes = fixture("acroform.pdf");
        let id = field_id(&bytes, "agree");
        let out = set_form_field(&bytes, id, "1").unwrap();
        let agree = form_fields(&out, 0)
            .unwrap()
            .into_iter()
            .find(|f| f.name == "agree")
            .unwrap();
        assert!(agree.checked);
        let doc = lopdf::Document::load_mem(&out).unwrap();
        let w = doc.get_dictionary((id, 0)).unwrap();
        assert_eq!(w.get(b"V").unwrap().as_name().unwrap(), b"Yes");
        assert_eq!(w.get(b"AS").unwrap().as_name().unwrap(), b"Yes");
    }

    /// REQ-FRM-50, REQ-FRM-30
    #[test]
    fn chosen_combo_and_list_values_get_value_and_appearance() {
        let bytes = fixture("acroform.pdf");
        let size = field_id(&bytes, "size");
        let out = set_form_field(&bytes, size, "Large").unwrap();
        let f = form_fields(&out, 0).unwrap();
        let combo = f.iter().find(|f| f.name == "size").unwrap();
        assert_eq!(combo.value, "Large");
        assert_eq!(combo.options, ["Small", "Medium", "Large"]);
        assert!(normal_appearance(&out, size)
            .unwrap()
            .contains("(Large) Tj"));
        let tags = field_id(&out, "tags");
        let out = set_form_field(&out, tags, "Three").unwrap();
        let list = form_fields(&out, 0)
            .unwrap()
            .into_iter()
            .find(|f| f.name == "tags")
            .unwrap();
        assert_eq!(list.value, "Three");
        assert!(normal_appearance(&out, tags)
            .unwrap()
            .contains("(Three) Tj"));
    }

    /// REQ-FRM-10, REQ-FRM-20
    #[test]
    fn lists_and_fills_text_and_checkbox_fields() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = form_fixture(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap());
        let f = form_fields(&bytes, 0).unwrap();
        assert_eq!(
            f.iter()
                .map(|f| (f.kind, f.name.as_str()))
                .collect::<Vec<_>>(),
            [("text", "name"), ("checkbox", "ok")]
        );
        assert!(form_fields(&bytes, 1).unwrap().is_empty());
        e.open(DocId(60), 1, "f", bytes.clone().into()).unwrap();
        let plain = e.render(DocId(60), 0, 1.0).unwrap();
        let filled = set_form_field(&bytes, f[0].id, "Zoë (1)").unwrap();
        let filled = set_form_field(&filled, f[1].id, "x").unwrap();
        let g = form_fields(&filled, 0).unwrap();
        assert_eq!((g[0].value.as_str(), g[1].checked), ("Zoë (1)", true));
        e.open(DocId(61), 1, "f", filled.clone().into()).unwrap();
        assert_ne!(plain.rgba, e.render(DocId(61), 0, 1.0).unwrap().rgba);
        let cleared = set_form_field(&filled, f[1].id, "").unwrap();
        assert!(!form_fields(&cleared, 0).unwrap()[1].checked);
        assert!(set_form_field(&bytes, 99999, "x").is_err());
    }

    /// REQ-FRM-10
    #[test]
    fn all_form_fields_match_the_fields_of_each_page() {
        let bytes = form_fixture(&fixture("multipage.pdf"));
        let all = all_form_fields(&bytes).unwrap();
        assert_eq!(all.len() as u32, page_count(&bytes).unwrap());
        for (page, fields) in all.iter().enumerate() {
            assert_eq!(fields, &form_fields(&bytes, page as u32).unwrap());
        }
        assert_eq!(all[0].len(), 2);
    }

    /// REQ-FRM-20, REQ-FRM-30
    #[test]
    fn selects_radio_buttons_and_choices() {
        use lopdf::{dictionary, Document, Object, Stream};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut doc =
            Document::load_mem(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap())
                .unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let form = || {
            Stream::new(
                dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 20.into(), 20.into()] },
                Vec::new(),
            )
        };
        let (on, off) = (doc.add_object(form()), doc.add_object(form()));
        let group = doc.new_object_id();
        let mut kids = Vec::new();
        for (i, name) in ["A", "B"].iter().enumerate() {
            let y = 500 + 30 * i as i64;
            kids.push(doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "Parent" => group, "AS" => "Off", "Rect" => vec![50.into(), y.into(), 70.into(), (y + 20).into()], "AP" => dictionary! { "N" => dictionary! { *name => on, "Off" => off } } }));
        }
        doc.objects.insert(group, Object::Dictionary(dictionary! { "FT" => "Btn", "Ff" => 1 << 15, "T" => Object::string_literal("pick"), "Kids" => kids.iter().map(|k| Object::from(*k)).collect::<Vec<_>>() }));
        let combo = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Ch", "Ff" => 1 << 17, "T" => Object::string_literal("size"), "Opt" => vec![Object::string_literal("S"), Object::string_literal("M")], "Rect" => vec![50.into(), 400.into(), 150.into(), 420.into()] });
        let mut annots: Vec<Object> = kids.iter().map(|k| (*k).into()).collect();
        annots.push(combo.into());
        doc.get_dictionary_mut(page).unwrap().set("Annots", annots);
        let af = doc.add_object(dictionary! { "Fields" => vec![group.into(), combo.into()] });
        let r = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(r).unwrap().set("AcroForm", af);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();

        let f = form_fields(&bytes, 0).unwrap();
        assert_eq!(
            f.iter().map(|f| f.kind).collect::<Vec<_>>(),
            ["radio", "radio", "choice"]
        );
        assert_eq!(f[2].options, ["S", "M"]);
        let one = set_form_field(&bytes, f[0].id, "on").unwrap();
        let two = set_form_field(&one, f[1].id, "on").unwrap();
        let g = form_fields(&two, 0).unwrap();
        assert_eq!((g[0].checked, g[1].checked), (false, true));
        let none = set_form_field(&two, f[1].id, "").unwrap();
        assert!(form_fields(&none, 0).unwrap().iter().all(|f| !f.checked));
        let picked = set_form_field(&bytes, f[2].id, "M").unwrap();
        assert_eq!(form_fields(&picked, 0).unwrap()[2].value, "M");
    }

    /// REQ-FRM-70
    #[test]
    fn reset_restores_default_values() {
        use lopdf::{Document, Object};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = form_fixture(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap());
        let f = form_fields(&bytes, 0).unwrap();
        let filled = set_form_field(&bytes, f[0].id, "Zoë").unwrap();
        let filled = set_form_field(&filled, f[1].id, "x").unwrap();
        let cleared = reset_form(&filled).unwrap();
        let g = form_fields(&cleared, 0).unwrap();
        assert_eq!((g[0].value.as_str(), g[1].checked), ("", false));
        let mut doc = Document::load_mem(&filled).unwrap();
        doc.get_dictionary_mut((f[0].id, 0))
            .unwrap()
            .set("DV", Object::string_literal("Standard"));
        doc.get_dictionary_mut((f[1].id, 0))
            .unwrap()
            .set("DV", Object::Name(b"Yes".to_vec()));
        let mut with_defaults = Vec::new();
        doc.save_to(&mut with_defaults).unwrap();
        let back = form_fields(&reset_form(&with_defaults).unwrap(), 0).unwrap();
        assert_eq!(
            (back[0].value.as_str(), back[1].checked),
            ("Standard", true)
        );
    }

    /// REQ-FRM-80
    #[test]
    fn flatten_draws_field_appearances_and_removes_fields() {
        use lopdf::Document;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = form_fixture(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap());
        let f = form_fields(&bytes, 0).unwrap();
        let filled = set_form_field(&bytes, f[0].id, "Zoë (1)").unwrap();
        let filled = set_form_field(&filled, f[1].id, "x").unwrap();
        let flat = flatten_form(&filled).unwrap();
        assert!(form_fields(&flat, 0).unwrap().is_empty());
        let doc = Document::load_mem(&flat).unwrap();
        assert!(!doc.catalog().unwrap().has(b"AcroForm"));
        let page = *doc.get_pages().get(&1).unwrap();
        assert!(doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        e.open(DocId(80), 1, "filled", filled.clone().into())
            .unwrap();
        e.open(DocId(81), 1, "flat", flat.clone().into()).unwrap();
        assert_eq!(
            e.render(DocId(80), 0, 1.0).unwrap().rgba,
            e.render(DocId(81), 0, 1.0).unwrap().rgba
        );
    }

    fn inherited_resources_and_contents_array(bytes: &[u8], page: u32) -> Vec<u8> {
        use lopdf::{Document, Object};
        let mut doc = Document::load_mem(bytes).unwrap();
        let id = *doc.get_pages().get(&(page + 1)).unwrap();
        let p = doc.get_dictionary(id).unwrap().clone();
        let res = doc
            .dereference(p.get(b"Resources").unwrap())
            .unwrap()
            .1
            .clone();
        let parts = match p.get(b"Contents").unwrap() {
            Object::Array(a) => a.clone(),
            o => vec![o.clone()],
        };
        let contents = doc.add_object(Object::Array(parts));
        let parent = p.get(b"Parent").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(parent)
            .unwrap()
            .set("Resources", res);
        let p = doc.get_dictionary_mut(id).unwrap();
        p.remove(b"Resources");
        p.set("Contents", contents);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn page_setup(bytes: &[u8], page: u32) -> (Vec<Vec<u8>>, Vec<Vec<u8>>, bool) {
        let doc = lopdf::Document::load_mem(bytes).unwrap();
        let id = *doc.get_pages().get(&(page + 1)).unwrap();
        let p = doc.get_dictionary(id).unwrap();
        let fonts = util::page_resources(&doc, id)
            .unwrap()
            .get(b"Font")
            .and_then(|f| Ok(doc.dereference(f)?.1.as_dict()?.clone()))
            .map(|f| f.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default();
        let direct = p.get(b"Contents").unwrap().as_array().is_ok();
        let streams = util::page_contents(&doc, p)
            .iter()
            .map(|o| {
                let s = doc.dereference(o).unwrap().1.as_stream().unwrap();
                s.decompressed_content()
                    .unwrap_or_else(|_| s.content.clone())
            })
            .collect();
        (fonts, streams, direct)
    }

    /// REQ-SIG-110, REQ-OCR-20, REQ-FRM-80: page edits keep resources inherited from the page tree, flatten
    /// a contents array and isolate the original content in `q`/`Q`.
    #[test]
    fn page_edits_keep_inherited_resources_and_flat_contents() {
        let multi = fixture("multipage.pdf");
        let (fonts, _, _) = page_setup(&multi, 0);
        assert!(!fonts.is_empty());
        let has_fonts = |out: &[u8], extra: Option<&[u8]>| {
            let (got, streams, direct) = page_setup(out, 0);
            assert!(direct);
            for f in fonts.iter().map(Vec::as_slice).chain(extra) {
                assert!(
                    got.iter().any(|g| g == f),
                    "{:?}",
                    String::from_utf8_lossy(f)
                );
            }
            assert_eq!(streams.first().unwrap(), b"q\n");
            assert!(streams.last().unwrap().starts_with(b"\nQ"));
        };
        let base = inherited_resources_and_contents_array(&multi, 0);
        has_fonts(
            &embed_image(&base, 0, [10.0, 10.0, 20.0, 20.0], &red_png()).unwrap(),
            None,
        );
        has_fonts(
            &add_text_layer(&base, 0, &[], 1.0).unwrap(),
            Some(b"AnnowltateOcr".as_slice()),
        );
        let form = inherited_resources_and_contents_array(&form_fixture(&multi), 0);
        has_fonts(&flatten_form(&form).unwrap(), None);
    }

    /// REQ-FRM-10, REQ-FRM-20: a field with several widgets shows the new value in every widget.
    #[test]
    fn set_field_updates_every_widget_of_the_field() {
        use lopdf::{dictionary, Document, Object};
        let mut doc = Document::load_mem(&fixture("multipage.pdf")).unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let rect =
            |y: i64| -> Vec<Object> { vec![50.into(), y.into(), 70.into(), (y + 20).into()] };
        let state = |doc: &mut Document| {
            let on = doc.add_object(lopdf::Stream::new(
                dictionary! { "Subtype" => "Form", "BBox" => rect(0) },
                b"0 0 20 20 re f".to_vec(),
            ));
            dictionary! { "N" => dictionary! { "Yes" => on, "Off" => on } }
        };
        let text = doc.add_object(dictionary! { "FT" => "Tx", "T" => Object::string_literal("t") });
        let check =
            doc.add_object(dictionary! { "FT" => "Btn", "T" => Object::string_literal("c") });
        let mut widgets = Vec::new();
        for (parent, y) in [(text, 600), (text, 560), (check, 500), (check, 460)] {
            let mut w = dictionary! { "Type" => "Annot", "Subtype" => "Widget", "Parent" => parent, "F" => 4, "Rect" => rect(y) };
            if parent == check {
                w.set("AP", state(&mut doc));
                w.set("AS", "Off");
            }
            widgets.push(doc.add_object(w));
        }
        doc.get_dictionary_mut(text)
            .unwrap()
            .set("Kids", vec![widgets[0].into(), widgets[1].into()]);
        doc.get_dictionary_mut(check)
            .unwrap()
            .set("Kids", vec![widgets[2].into(), widgets[3].into()]);
        doc.get_dictionary_mut(page).unwrap().set(
            "Annots",
            widgets.iter().map(|w| (*w).into()).collect::<Vec<Object>>(),
        );
        let form = doc.add_object(dictionary! { "Fields" => vec![text.into(), check.into()] });
        let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(root).unwrap().set("AcroForm", form);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let out = set_form_field(&bytes, widgets[0].0, "both").unwrap();
        let out = set_form_field(&out, widgets[3].0, "x").unwrap();
        for w in &widgets[..2] {
            assert!(normal_appearance(&out, w.0).unwrap().contains("(both) Tj"));
        }
        let doc = Document::load_mem(&out).unwrap();
        for w in &widgets[2..] {
            let d = doc.get_dictionary(*w).unwrap();
            assert_eq!(d.get(b"AS").unwrap().as_name().unwrap(), b"Yes");
        }
    }

    /// REQ-VIW-370: a print tile with annotations carries the form values that the screen shows.
    #[test]
    fn print_tile_shows_form_values() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/acroform.pdf")).unwrap();
        let f = form_fields(&bytes, 0).unwrap();
        let filled = set_form_field(&bytes, f[0].id, "Printed value").unwrap();
        e.open(DocId(90), 1, "empty", bytes.clone().into()).unwrap();
        e.open(DocId(91), 1, "filled", filled.into()).unwrap();
        let tile = |id| {
            e.render_tile_with(DocId(id), 0, 1.0, 0, 0, true)
                .unwrap()
                .rgba
        };
        assert_ne!(tile(90), tile(91));
    }

    /// REQ-FRM-10, REQ-FRM-40
    #[test]
    fn orders_fields_by_position_and_wraps_multiline_text() {
        use lopdf::{dictionary, Document, Object};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut doc =
            Document::load_mem(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap())
                .unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let text = |doc: &mut Document, name: &str, ff: i64, rect: [i64; 4]| {
            doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "T" => Object::string_literal(name), "Ff" => ff, "Rect" => rect.map(Object::from).to_vec() })
        };
        let c = text(&mut doc, "c", 0, [50, 100, 250, 120]);
        let b = text(&mut doc, "b", 0, [300, 700, 500, 720]);
        let a = text(&mut doc, "a", 0, [50, 700, 250, 720]);
        let m = text(&mut doc, "m", 1 << 12, [50, 400, 250, 500]);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Annots", [c, b, a, m].map(Object::Reference).to_vec());
        let save = |doc: &mut Document| {
            let mut out = Vec::new();
            doc.save_to(&mut out).unwrap();
            out
        };
        let names = |bytes: &[u8]| {
            form_fields(bytes, 0)
                .unwrap()
                .into_iter()
                .map(|f| f.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&save(&mut doc)), ["a", "b", "m", "c"]);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Tabs", Object::Name(b"C".to_vec()));
        assert_eq!(names(&save(&mut doc)), ["a", "m", "c", "b"]);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Tabs", Object::Name(b"A".to_vec()));
        assert_eq!(names(&save(&mut doc)), ["c", "b", "a", "m"]);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Tabs", Object::Name(b"R".to_vec()));
        let bytes = save(&mut doc);
        let f = form_fields(&bytes, 0).unwrap();
        let by = |n: &str| f.iter().find(|f| f.name == n).unwrap();
        assert!(by("m").multiline && !by("a").multiline);
        let filled = set_form_field(
            &bytes,
            by("m").id,
            "aaaa bbbb cccc dddd eeee ffff gggg hhhh\nend",
        )
        .unwrap();
        let d = Document::load_mem(&filled).unwrap();
        let ap = d
            .get_dictionary((by("m").id, 0))
            .unwrap()
            .get(b"AP")
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"N")
            .unwrap()
            .as_reference()
            .unwrap();
        let content = String::from_utf8(
            d.get_object(ap)
                .unwrap()
                .as_stream()
                .unwrap()
                .decompressed_content()
                .unwrap(),
        )
        .unwrap();
        assert!(
            content.contains("(aaaa bbbb cccc dddd eeee ffff) Tj T* (gggg hhhh) Tj T* (end) Tj ET")
        );
    }

    /// REQ-PGE-250, REQ-PGE-280
    #[test]
    fn redaction_removes_the_text_under_the_box() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let multi = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(70), 1, "m", multi.clone().into()).unwrap();
        let info = e.render(DocId(70), 0, 2.0).unwrap();
        let (w, h) = (info.width, info.height);
        let mut px = info.rgba.clone();
        burn(
            &mut px,
            w,
            h,
            2.0,
            &[[0.0, 0.0, 10_000.0, 10_000.0]],
            [0, 0, 0],
        );
        let out = flatten_page(&multi, 0, &px, w, h, 2.0).unwrap();
        e.open(DocId(71), 2, "m", out.clone().into()).unwrap();
        assert_eq!(page_count(&out).unwrap(), 4);
        let all = [0.0, 0.0, 10_000.0, 10_000.0];
        assert!(!e.text_in(DocId(70), 0, all).unwrap().trim().is_empty());
        assert!(e.text_in(DocId(71), 0, all).unwrap().trim().is_empty());
        let after = e.render(DocId(71), 0, 2.0).unwrap();
        assert!(after
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[..3] == [0, 0, 0]));
        assert!(flatten_page(&multi, 9, &px, w, h, 2.0).is_err());
        assert!(flatten_page(&multi, 0, &px[..8], w, h, 2.0).is_err());
    }

    fn dict<const N: usize>(pairs: [(&str, lopdf::Object); N]) -> lopdf::Dictionary {
        let mut d = lopdf::Dictionary::new();
        for (k, v) in pairs {
            d.set(k, v);
        }
        d
    }

    fn rotation_of(bytes: &[u8]) -> i64 {
        let doc = lopdf::Document::load_mem(bytes).unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        doc.get_dictionary(page)
            .unwrap()
            .get(b"Rotate")
            .and_then(lopdf::Object::as_i64)
            .unwrap_or(0)
    }

    /// REQ-PGE-110: each quarter turn adds 90 degrees, and four turns return to the start.
    #[test]
    fn quarter_turns_step_through_all_rotations_both_ways() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        e.open(DocId(1), 1, "m", bytes.into()).unwrap();
        let turn = |edit: PageEdit| {
            e.edit_page(DocId(1), 0, edit).unwrap();
            rotation_of(&e.save(DocId(1)).unwrap())
        };
        let cw: Vec<i64> = (0..4).map(|_| turn(PageEdit::RotateCw)).collect();
        assert_eq!(cw, [90, 180, 270, 0]);
        let ccw: Vec<i64> = (0..4).map(|_| turn(PageEdit::RotateCcw)).collect();
        assert_eq!(ccw, [270, 180, 90, 0]);
    }

    /// REQ-TAB-190: a closed document is gone, and its bytes are not rebuilt on the next request.
    #[test]
    fn closed_document_is_not_rebuilt_from_its_bytes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        e.open(DocId(1), 1, "a.pdf", multipage_bytes()).unwrap();
        e.close(DocId(1));
        assert!(!e.handle_open(DocId(1)));
        assert!(e.render(DocId(1), 0, 1.0).is_err());
    }

    /// REQ-TAB-190: closing one document leaves the least recently used order of the others intact.
    #[test]
    fn closing_a_document_keeps_eviction_order_of_the_others() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = multipage_bytes();
        for id in 1..=9 {
            e.open(DocId(id), 0, "a.pdf", bytes.clone()).unwrap();
        }
        e.close(DocId(9));
        for id in 10..=11 {
            e.open(DocId(id), 0, "a.pdf", bytes.clone()).unwrap();
        }
        assert!(!e.handle_open(DocId(2)));
        assert!(e.handle_open(DocId(3)));
        assert!(e.handle_open(DocId(11)));
    }

    /// REQ-MET-10: a title of only whitespace shows the file name instead.
    #[test]
    fn blank_title_falls_back_to_the_file_name() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let mut doc = lopdf::Document::load_mem(&multipage_bytes()).unwrap();
        let info = doc.add_object(dict([("Title", lopdf::Object::string_literal("   "))]));
        doc.trailer.set("Info", info);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        let got = e.open(DocId(1), 1, "named.pdf", out.into()).unwrap();
        assert_eq!(got.title, "named.pdf");
    }

    fn add_bookmarks(
        doc: &mut lopdf::Document,
        page: lopdf::ObjectId,
        parent: lopdf::ObjectId,
        count: usize,
        depth: usize,
    ) -> Option<(lopdf::ObjectId, lopdf::ObjectId)> {
        let ids: Vec<lopdf::ObjectId> = (0..count).map(|_| doc.new_object_id()).collect();
        for (i, &id) in ids.iter().enumerate() {
            let mut item = lopdf::Dictionary::new();
            item.set("Title", lopdf::Object::string_literal(format!("Mark {i}")));
            item.set("Parent", parent);
            item.set(
                "Dest",
                vec![page.into(), lopdf::Object::Name(b"Fit".to_vec())],
            );
            if i > 0 {
                item.set("Prev", ids[i - 1]);
            }
            if let Some(&next) = ids.get(i + 1) {
                item.set("Next", next);
            }
            if depth > 0 {
                if let Some((first, last)) = add_bookmarks(doc, page, id, 1, depth - 1) {
                    item.set("First", first);
                    item.set("Last", last);
                }
            }
            doc.set_object(id, item);
        }
        Some((*ids.first()?, *ids.last()?))
    }

    fn bookmarked_fixture(count: usize, depth: usize) -> Vec<u8> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut doc =
            lopdf::Document::load_mem(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap())
                .unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let outlines = doc.new_object_id();
        let (first, last) = add_bookmarks(&mut doc, page, outlines, count, depth).unwrap();
        doc.set_object(
            outlines,
            dict([
                ("Type", "Outlines".into()),
                ("First", first.into()),
                ("Last", last.into()),
            ]),
        );
        let catalog = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(catalog)
            .unwrap()
            .set("Outlines", outlines);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn outline_levels(items: &[OutlineItem]) -> usize {
        items.first().map_or(0, |i| 1 + outline_levels(&i.children))
    }

    /// REQ-VIW-301: the outline keeps at most `OUTLINE_MAX_NODES` items and `OUTLINE_MAX_DEPTH + 1` levels.
    #[test]
    fn outline_stops_at_the_node_and_depth_limits() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        e.open(
            DocId(1),
            1,
            "o",
            bookmarked_fixture(OUTLINE_MAX_NODES + 1, 0).into(),
        )
        .unwrap();
        assert_eq!(e.outline(DocId(1)).unwrap().len(), OUTLINE_MAX_NODES);
        e.open(
            DocId(2),
            1,
            "o",
            bookmarked_fixture(1, OUTLINE_MAX_DEPTH + 3).into(),
        )
        .unwrap();
        let levels = outline_levels(&e.outline(DocId(2)).unwrap());
        assert_eq!(levels, OUTLINE_MAX_DEPTH + 1);
    }

    /// REQ-VIW-260, REQ-VIW-270: a web link keeps its box, and other link schemes are dropped.
    #[test]
    fn web_links_keep_their_box_and_other_schemes_are_dropped() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let mut doc =
            lopdf::Document::load_mem(&std::fs::read(root.join("fixtures/multipage.pdf")).unwrap())
                .unwrap();
        let page = *doc.get_pages().get(&1).unwrap();
        let mut annots = Vec::new();
        for (rect, uri) in [
            ([100, 600, 200, 620], "https://example.com"),
            ([100, 500, 200, 520], "javascript:app.alert(1)"),
        ] {
            let action = dict([
                ("S", "URI".into()),
                ("URI", lopdf::Object::string_literal(uri)),
            ]);
            let annot = doc.add_object(dict([
                ("Type", "Annot".into()),
                ("Subtype", "Link".into()),
                (
                    "Rect",
                    rect.iter()
                        .map(|&v| lopdf::Object::Integer(v))
                        .collect::<Vec<_>>()
                        .into(),
                ),
                ("A", lopdf::Object::Dictionary(action)),
            ]));
            annots.push(lopdf::Object::Reference(annot));
        }
        doc.get_dictionary_mut(page).unwrap().set("Annots", annots);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        let info = e.open(DocId(2), 1, "l", out.into()).unwrap();
        let page_h = info.pages[0].height;
        let links = e.links(DocId(2), 0).unwrap();
        let web = links
            .iter()
            .find(|l| matches!(&l.target, LinkTarget::Uri { uri } if uri == "https://example.com"))
            .unwrap();
        assert_rect_near(
            &[web.x, web.y, web.width, web.height],
            &[100.0, page_h - 620.0, 100.0, 20.0],
            "web link",
        );
        assert!(!links.iter().any(
            |l| matches!(&l.target, LinkTarget::Uri { uri } if uri.starts_with("javascript"))
        ));
    }

    /// REQ-VIW-140: tiles at the right and bottom edge are cut to the remaining page size.
    #[test]
    fn edge_tiles_are_cut_to_the_remaining_page_size() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let bytes = std::fs::read(root.join("fixtures/multipage.pdf")).unwrap();
        let info = e.open(DocId(1), 1, "m", bytes.into()).unwrap();
        let page = info.pages[0];
        let (w, h) = (page.width.round() as u32, page.height.round() as u32);
        let first = e.render_tile_with(DocId(1), 0, 1.0, 0, 0, true).unwrap();
        assert_eq!((first.width, first.height), (TILE_SIZE, TILE_SIZE));
        let edge = e.render_tile_with(DocId(1), 0, 1.0, 1, 1, true).unwrap();
        assert_eq!((edge.width, edge.height), (w - TILE_SIZE, h - TILE_SIZE));
    }

    /// A US Letter page with Helvetica as `/F1` and the given content stream.
    fn text_runs_fixture(content: &str) -> Vec<u8> {
        let mut doc = lopdf::Document::with_version("1.5");
        let pages = doc.new_object_id();
        let font = doc.add_object(dict([
            ("Type", "Font".into()),
            ("Subtype", "Type1".into()),
            ("BaseFont", "Helvetica".into()),
        ]));
        let contents = doc.add_object(lopdf::Stream::new(
            lopdf::Dictionary::new(),
            content.as_bytes().to_vec(),
        ));
        let fonts = dict([("F1", font.into())]);
        let page = doc.add_object(dict([
            ("Type", "Page".into()),
            ("Parent", pages.into()),
            (
                "MediaBox",
                vec![0.into(), 0.into(), 612.into(), 792.into()].into(),
            ),
            (
                "Resources",
                lopdf::Object::Dictionary(dict([("Font", lopdf::Object::Dictionary(fonts))])),
            ),
            ("Contents", contents.into()),
        ]));
        doc.set_object(
            pages,
            dict([
                ("Type", "Pages".into()),
                ("Kids", vec![page.into()].into()),
                ("Count", 1.into()),
            ]),
        );
        let catalog = doc.add_object(dict([("Type", "Catalog".into()), ("Pages", pages.into())]));
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn text_lines_engine() -> PdfiumEngine {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let e = PdfiumEngine::new(&root.join("vendor/pdfium/current")).unwrap();
        let content = "BT /F1 12 Tf 100 700 Td (Alpha Beta) Tj ET\n\
            BT /F1 12 Tf 100 680 Td (Gamma Delta) Tj ET\n\
            BT /F1 24 Tf 100 600 Td [(Big) 1361.7 (x)] TJ ET\n\
            BT /F1 12 Tf 100 550 Td (Echo) Tj ET\n\
            BT /F1 12 Tf 420 550 Td (Zed) Tj ET\n\
            BT /F1 12 Tf 160 550 Td (Foxtrot) Tj ET\n\
            BT /F1 24 Tf 100 400 Td (Big) Tj ET\n\
            BT /F1 12 Tf 100 500 Td (Hotel India) Tj 0 -20 Td (Juliet) Tj ET\n\
            BT /F1 24 Tf 100 300 Td [(Big)] TJ 8 Ts [1361.7 (x)] TJ 0 Ts ET\n";
        e.open(DocId(1), 1, "t", text_runs_fixture(content).into())
            .unwrap();
        e
    }

    fn first_hit(e: &PdfiumEngine, query: &str) -> [f32; 4] {
        e.search(DocId(1), query, false).unwrap()[0].rects[0]
    }

    /// REQ-ANN-10, REQ-ANN-30: a snapped rect holds each text line in the drag and no text outside it.
    #[test]
    fn snapped_lines_stay_inside_the_drag_and_apart_from_each_other() {
        let e = text_lines_engine();
        let (alpha, gamma, beta) = (
            first_hit(&e, "Alpha Beta"),
            first_hit(&e, "Gamma Delta"),
            first_hit(&e, "Beta"),
        );
        let both = [
            90.0,
            alpha[1] - 2.0,
            300.0,
            gamma[1] + gamma[3] - alpha[1] + 4.0,
        ];
        let lines = e.snap_text(DocId(1), 0, both).unwrap();
        assert_eq!(lines.len(), 2);
        for (line, hit) in lines.iter().zip([alpha, gamma]) {
            assert!(line[1] <= hit[1] + 0.5 && line[1] + line[3] >= hit[1] + hit[3] - 0.5);
            assert!(line[0] <= hit[0] + 0.5 && line[0] + line[2] >= hit[0] + hit[2] - 0.5);
        }
        let one = [90.0, alpha[1] - 2.0, 300.0, alpha[3] + 4.0];
        assert_eq!(e.snap_text(DocId(1), 0, one).unwrap().len(), 1);
        let left = [90.0, alpha[1] - 2.0, beta[0] - 91.0, alpha[3] + 4.0];
        let cut = e.snap_text(DocId(1), 0, left).unwrap();
        assert_eq!(cut.len(), 1);
        assert!(
            cut[0][0] + cut[0][2] <= beta[0] + 0.5,
            "{cut:?} runs into Beta at {beta:?}"
        );
    }

    /// REQ-ANN-10: the line box grows to cover glyphs of other sizes and overlapping glyphs.
    #[test]
    fn snapped_line_box_covers_mixed_size_and_overlapping_glyphs() {
        let e = text_lines_engine();
        let mixed = e
            .snap_text(DocId(1), 0, [90.0, 160.0, 300.0, 50.0])
            .unwrap();
        let solo = e
            .snap_text(DocId(1), 0, [90.0, 360.0, 300.0, 50.0])
            .unwrap();
        assert_eq!(mixed.len(), 1);
        assert_eq!(solo.len(), 1);
        assert_rect_near(
            &[mixed[0][0], mixed[0][1] + 200.0, mixed[0][2], mixed[0][3]],
            &solo[0],
            "line box",
        );
    }

    /// REQ-ANN-10: text outside the drag ends a run, so later text on the same baseline starts a new rect.
    #[test]
    fn text_outside_the_drag_splits_a_line() {
        let e = text_lines_engine();
        let (echo, foxtrot) = (first_hit(&e, "Echo"), first_hit(&e, "Foxtrot"));
        let runs = e
            .snap_text(DocId(1), 0, [90.0, echo[1] - 2.0, 290.0, echo[3] + 4.0])
            .unwrap();
        assert_eq!(runs.len(), 2);
        assert!(runs[0][0] + runs[0][2] < foxtrot[0]);
        assert!((runs[1][0] - 160.0).abs() < 0.5, "{runs:?} vs {foxtrot:?}");
    }

    /// REQ-ANN-10: a new text line inside one text object still ends the snapped run.
    #[test]
    fn snap_breaks_lines_within_one_text_object() {
        let e = text_lines_engine();
        let (hotel, juliet) = (first_hit(&e, "Hotel India"), first_hit(&e, "Juliet"));
        let lines = e
            .snap_text(
                DocId(1),
                0,
                [
                    90.0,
                    hotel[1] - 2.0,
                    300.0,
                    juliet[1] + juliet[3] - hotel[1] + 4.0,
                ],
            )
            .unwrap();
        assert_eq!(lines.len(), 2);
        assert!(lines[0][1] < lines[1][1]);
        assert!(
            lines[0][1] <= hotel[1] + 0.5
                && lines[1][1] + lines[1][3] >= juliet[1] + juliet[3] - 0.5
        );
    }

    /// REQ-ANN-10: a snapped rect around one glyph is as wide as the glyph advance.
    #[test]
    fn snap_of_one_glyph_is_its_advance_width() {
        let e = text_lines_engine();
        let zed = first_hit(&e, "Zed");
        let z = e
            .snap_text(DocId(1), 0, [415.0, zed[1] - 2.0, 10.0, zed[3] + 4.0])
            .unwrap();
        assert_eq!(z.len(), 1);
        assert!((z[0][2] - 7.332).abs() < 0.5, "{z:?}");
    }

    /// REQ-VIW-310: text_in starts a new line between text lines, and a zero-sized region selects nothing.
    #[test]
    fn text_in_breaks_lines_and_ignores_zero_sized_regions() {
        let e = text_lines_engine();
        let (alpha, gamma, beta) = (
            first_hit(&e, "Alpha Beta"),
            first_hit(&e, "Gamma Delta"),
            first_hit(&e, "Beta"),
        );
        let region = [
            90.0,
            alpha[1] - 2.0,
            300.0,
            gamma[1] + gamma[3] - alpha[1] + 4.0,
        ];
        assert_eq!(
            e.text_in(DocId(1), 0, region).unwrap(),
            "Alpha Beta\nGamma Delta"
        );
        assert_eq!(
            e.text_in(DocId(1), 0, [90.0, 460.0, 200.0, 40.0]).unwrap(),
            "Big\n \nx"
        );
        let (x, y) = (beta[0] + 2.0, beta[1] + beta[3] / 2.0);
        assert_eq!(e.text_in(DocId(1), 0, [x, y, 0.0, 0.0]).unwrap(), "Beta");
        assert_eq!(e.text_in(DocId(1), 0, [x, y, 0.0, 5.0]).unwrap(), "");
        assert_eq!(e.text_in(DocId(1), 0, [x, y, 5.0, 0.0]).unwrap(), "");
    }

    /// REQ-NFR-30: render queue serves tile renders ahead of background links and full-page text queries.
    #[test]
    fn actor_queue_prioritizes_renders_over_background_queries() {
        let q = ActorQueue::new();
        let (tx_links, _rx_links) = channel();
        let (tx_span, _rx_span) = channel();
        let (tx_render, _rx_render) = channel();
        q.push(Msg::Links {
            id: DocId(1),
            page: 0,
            reply: tx_links,
        })
        .unwrap();
        q.push(Msg::Span {
            id: DocId(1),
            page: 0,
            start: 0,
            end: 0x7fff_ffff,
            reply: tx_span,
        })
        .unwrap();
        q.push(Msg::Render {
            id: DocId(1),
            page: 0,
            scale: 2.0,
            tile: Some((0, 0)),
            annotations: true,
            reply: tx_render,
        })
        .unwrap();
        assert!(matches!(q.pop(), Some(Msg::Render { .. })));
        assert!(matches!(q.pop(), Some(Msg::Links { .. })));
        assert!(matches!(q.pop(), Some(Msg::Span { .. })));
    }

    /// REQ-NFR-30: raster cache slices tiles accurately, enforces its byte budget, and invalidates per doc.
    #[test]
    fn render_cache_evicts_lru_and_invalidates_doc() {
        let mut cache = RenderCache::default();
        let k1 = RenderKey {
            doc: DocId(1),
            page: 0,
            scale_bits: 1.0f32.to_bits(),
            annotations: true,
            tile: None,
        };
        let k2 = RenderKey {
            doc: DocId(2),
            page: 0,
            scale_bits: 1.0f32.to_bits(),
            annotations: true,
            tile: None,
        };
        let half = RASTER_CACHE_MAX_BYTES / 2;
        cache.insert(
            k1,
            CachedBitmap {
                width: 1,
                height: 1,
                rgba: vec![1; half].into(),
            },
        );
        cache.insert(
            k2,
            CachedBitmap {
                width: 1,
                height: 1,
                rgba: vec![2; half].into(),
            },
        );
        assert!(cache.get(k1).is_some());
        let k3 = RenderKey {
            doc: DocId(1),
            page: 1,
            scale_bits: 1.0f32.to_bits(),
            annotations: true,
            tile: None,
        };
        cache.insert(
            k3,
            CachedBitmap {
                width: 1,
                height: 1,
                rgba: vec![3; half].into(),
            },
        );
        // k1 was touched most recently so k2 was evicted.
        assert!(cache.get(k2).is_none());
        assert!(cache.get(k1).is_some());
        assert!(cache.get(k3).is_some());
        cache.invalidate_doc(DocId(1));
        assert!(cache.get(k1).is_none());
        assert!(cache.get(k3).is_none());
        assert_eq!(cache.bytes, 0);
    }

    /// REQ-NFR-30: page edits invalidate cached tiles so rotated pages render with the new orientation.
    #[test]
    fn edit_page_invalidates_cached_tiles() {
        let e = test_support::engine();
        let id = DocId(77);
        e.open(id, 0, "m", test_support::fixture("multipage.pdf").into())
            .unwrap();
        let before = e.render_tile(id, 0, 1.0, 0, 0).unwrap();
        e.edit_page(id, 0, PageEdit::RotateCw).unwrap();
        let after = e.render_tile(id, 0, 1.0, 0, 0).unwrap();
        assert_ne!(before.rgba, after.rgba);
    }

    /// REQ-NFR-30: render_page_frame and render_tile_frame return matching framed RGBA payloads and share cache.
    #[test]
    fn page_frame_and_tile_frame_match_and_bytes_arc_skips_save() {
        let e = test_support::engine();
        let id = DocId(78);
        let src: Arc<[u8]> = test_support::fixture("multipage.pdf").into();
        e.open(id, 0, "m", Arc::clone(&src)).unwrap();
        let fast = e.bytes_arc(id).unwrap();
        assert!(Arc::ptr_eq(&fast, &src));
        let page_frame = e.render_page_frame(id, 0, 1.0, true).unwrap();
        let w = u32::from_le_bytes(page_frame[0..4].try_into().unwrap());
        let h = u32::from_le_bytes(page_frame[4..8].try_into().unwrap());
        assert_eq!(page_frame.len(), 8 + (w as usize) * (h as usize) * 4);
        let tile_frame = e.render_tile_frame(id, 0, 1.0, 0, 0, true).unwrap();
        let tw = u32::from_le_bytes(tile_frame[0..4].try_into().unwrap());
        let th = u32::from_le_bytes(tile_frame[4..8].try_into().unwrap());
        assert_eq!(tw, w.min(TILE_SIZE));
        assert_eq!(th, h.min(TILE_SIZE));
        assert_eq!(tile_frame.len(), 8 + (tw as usize) * (th as usize) * 4);
    }
}
