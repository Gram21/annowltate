# Architecture

Target architecture for annowltate. Fixed inputs: Tauri 2, Rust core, React 19, TypeScript, zustand, zod, Vite, Vitest, pdfium-render, lopdf.
The generated Mermaid diagrams live in `docs/architecture/c4.md` ([living-architecture.md](living-architecture.md)).
This file explains the decisions behind them.

## 1. Layers and dependency rule

Dependencies point inward. Adapters depend on the domain. The domain depends on no adapter.

```mermaid
flowchart LR
  subgraph WebView
    ui --> state --> platform --> model
    ui --> model
    state --> model
  end
  subgraph Rust
    app[src-tauri: annowltate] --> pdf & watch & ocr & synctex & domain
    pdf[annowltate-pdf] --> domain[annowltate-domain]
    watch[annowltate-watch] --> domain
    ocr[annowltate-ocr] --> domain
    synctex[annowltate-synctex] --> domain
  end
  platform -. IPC and owl:// protocol .-> app
```

### Rust crates

| Crate | Role | Main dependencies | Must not depend on |
|---|---|---|---|
| `annowltate-domain` | Shared types (`DocId`, `DocInfo`, `Session`, `Settings`), `DomainError` codes, and the port traits `PdfEngine`, `Ocr`, `SourceMap`, `SourceFiles`, `SettingsStore`, `ComponentStore`, `Downloader`. Exception: the `Downloader` adapter `Https` lives in `src-tauri/src/ocr_components.rs`, not in an adapter crate. The only use-case code is `install`, `remove`, and `status` in `components.rs`. A `usecase` module does not exist yet. `SignatureProvider` is planned. | `serde`, `thiserror` | Every other crate, `tauri`, any FFI crate |
| `annowltate-pdf` | Implements `PdfEngine` as `PdfiumEngine` (pdfium-render, one render actor thread). Edits and saves use lopdf in several functions (annotations, forms, metadata, redaction, PDF/A). Planned: print file | `pdfium-render`, `lopdf`, `quick-xml`, `png` | Other adapters, `tauri` (`annowltate-ocr` is a dev-dependency only) |
| `annowltate-watch` | Implements `SourceFiles` (`FsSource`), `SettingsStore` (`JsonSettings`: `settings.json` with recent files, session, allowed domains, signatures, SyncTeX editor, saved groups), and `ComponentStore` (`FsComponents`: SHA-256 check, safe unpack, staged install for the OCR components). Also `FileWatch` (live reload) and `atomic_write`. The only crate that opens files in production code. | `notify`, `notify-debouncer-full`, `blake3`, `sha2`, `tar`, `flate2`, `serde_json` | Other adapters, `tauri` |
| `annowltate-ocr` | Implements `Ocr` as `TesseractCli`: bitmap in, words with boxes out | `annowltate-watch` (component paths), `png`, Tesseract CLI ([technology-choices.md](technology-choices.md#hard-features)) | Other adapters except `annowltate-watch`, `tauri` |
| `annowltate-sign` (planned, no crate yet) | Port `SignatureCleaner`: background removal, crop, recolor | `image`, `imageproc` | Other adapters, `tauri` |
| `annowltate-synctex` | Implements `SourceMap` as `SyncTexParser`: SyncTeX bytes in, forward and inverse queries out. Own parser, no third-party SyncTeX crate. | `flate2` ([technology-choices.md](technology-choices.md#synctex)) | Other adapters, `tauri` |
| `annowltate-print` (planned, no crate yet) | Port `Printer`: show the native print dialog and print a print file. One module per OS behind `cfg(target_os)` | `objc2-pdf-kit` (macOS), `windows` (Windows), `gtk` (Linux) ([technology-choices.md](technology-choices.md#print)) | Other adapters |
| `src-tauri` (package `annowltate`) | Composition root. Tauri setup, IPC handlers, `owl://` protocol, menu, authz session, actor wiring, CLI parse, editor process start | all crates, `tauri`, plugins | Nothing above it |

Target: use cases live in `annowltate-domain::usecase` and call ports only. This module does not exist yet. Current code: `components.rs` has the only use-case functions (`install`, `remove`, `status`). They call ports only. The other IPC handlers in `src-tauri/src/main.rs` call the crates directly. Unit tests use fakes of the ports, for example `FakeStore` in `crates/domain/src/components.rs`.
A later PAdES crate (for example `annowltate-pades`) implements `SignatureProvider` and needs no change in other crates ([section 17](#17-signature-extension-point)). The trait does not exist yet.

### Frontend layers (`src/`)

| Layer | Content | May import |
|---|---|---|
| `model` | Types, zod schemas, pure functions: page layout, zoom math, history, command registry | nothing |
| `platform` | The only code that imports `@tauri-apps/*`. IPC calls, event subscriptions, tile fetches. Each subscription listens only for events to the current window. | `model` |
| `state` | zustand stores per window: tabs and groups, document per tab, view per tab, tools, settings | `platform`, `model` |
| `ui` | React components. No direct `platform` import. Some `state` exports pass `platform` calls through, for example `loadLinks` in `store.ts`. `loadTile` adds a queue in front of the `platform` tile fetch | `state`, `model` |

The HTML file sets `<html lang="en">` as a static default. At runtime, `src/ui/App.tsx` sets `document.documentElement.lang` to the active locale.

## 2. IPC mapped to use cases

Command names use `snake_case` like SaiLoR. The frontend never sends a file path for reading or writing. It sends a `DocId` (a sequential `u64` counter from `new_doc_id` in `src-tauri/src/main.rs`) or asks the core to show a native dialog.

| IPC command or event | Use case | Requirements |
|---|---|---|
| `doc_open` (no argument: the core shows the dialog) and `doc_unlock { doc, password }` return no value. If the file is already open, the core reuses its `DocId`. The core then emits `doc:opened` and `doc:focus`. The frontend reads the `DocId` from the event. | `OpenDocument` | VIW-10--80, LIV-10, TAB-10, TAB-30, TAB-210 |
| `doc_close { doc }` (asks to save if dirty, then unloads the document), `tab_reopen`, `recent_list`, `recent_open`, `tab_load { doc }` (loads a deferred tab), `tab_relocate { doc }` (picks a new file for a deferred tab), `tab_detach { doc }` (opens the document in a new window), `tab_adopt { doc }` (reopens the document in the calling window and returns `DocInfo`), `tab_move { doc }` (moves a detached document back to the main window and emits `tab:incoming`), `window_new` (opens an empty window with its own tab bar) | `CloseDocument`, `OpenDocument` | PLT-120, TAB-40, TAB-120, TAB-130, TAB-140, VIW-310 |
| `session_save { session }`, `session_start_get`, `session_start_set { mode }`, `session_ask_pending`, `session_restore_last` (returns the last session to reopen), `app_ready` (returns the session to restore) | `ManageSession` | TAB-160--180 |
| `group_save`, `group_saved_list`, `group_saved_open`, `group_saved_delete` (saved tab groups in `settings.json`) | `ManageSession` | TAB-114 |
| `doc_view`, `doc_set_view` (page and zoom of a document) | `ManageSession` | TAB-160--180 |
| `doc_outline`, `doc_links`, `doc_metadata`, `doc_properties`, `doc_xmp`, `doc_signed` | `DescribeDocument` | VIW-100, VIW-220--300, MET-10--30, MET-70 |
| `owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}`, with an optional `/plain` suffix that renders without annotations | `RenderTile` | VIW-90, VIW-140, NFR-30 |
| `doc_text_rects { doc, page, region }`: one rectangle per text line in a region. `doc_text_span { doc, page, start, end }`, `doc_char_at { doc, page, point }`, `doc_unit_bounds { doc, page, index, unit }`, `doc_markup_rects`. `doc_text_words { doc, page }`: the words of a page with their boxes, for the link preview | `ExtractText` | VIW-285, VIW-310, ANN-10--30, PGE-210 |
| `doc_search { doc, query }` | `SearchText` | VIW-320, PGE-220 |
| `open_uri` (the core checks the scheme) | `OpenLink` | VIW-250--270 |
| `doc_markup`, `doc_annotate`, `doc_annotations`, `doc_annotation_move`, `doc_annotation_resize`, `doc_annotation_style`, `doc_annotation_contents`, `doc_annotation_reply`, `doc_annotation_delete`, `doc_annotation_remove`, `doc_place_signature` | `ApplyEdit` | ANN, SIG-90--110, MET-40 |
| `doc_form_fields`, `doc_form_set`, `doc_form_reset`, `doc_form_flatten` | `ApplyEdit` | FRM |
| `doc_set_metadata` | `ApplyEdit` | MET-40, MET-50 |
| `doc_page_edit`, `doc_pages_delete`, `doc_pages_move`, `doc_pages_insert_blank`, `doc_pages_insert_files`, `files_merge` (the core shows a file dialog and opens the merged PDF) | `ApplyEdit` | PGE-10--140 |
| `app_print` | `PrintDocument` | VIW-360--389 |
| `synctex_inverse { doc, page, x, y }`, `synctex_editor_get`, `synctex_editor_set { editor, locale }` | `InverseSearch` | SYN-50--80, SYN-100--130 |
| CLI `--synctex-forward` and second-instance argv, event `synctex:target { doc, page, rect }` | `ForwardSearch` | SYN-10--40, SYN-90--130 |
| `doc_undo`, `doc_redo` | `Undo`, `Redo` | ANN-190, FRM-180, PGE-140 |
| `doc_save`, `doc_save_as` | `SaveDocument` | PLT-70--100, SIG-130, MET-50--60 |
| `doc_redact { doc, pages: [{ page, rects }], sanitize, confirmed, fill }`, `fill` is RGB 0--255, black by default: one call for all marked pages. Marks live in the UI store, not in core state (ANN-270). Returns `{ raster_pages }`. | `ApplyRedaction` | PGE-240--310 |
| `doc_pages_extract`, `doc_pages_split` | `ExtractPages`, `SplitFile` | PGE-70--100 |
| `doc_ocr`, `ocr_cancel`, `ocr_languages` | `RunOcr` | OCR-10--100 |
| `components_status`, `components_install`, `components_remove`, `components_cancel`; event `ocr:component_progress` | `ManageComponents` | OCR-110--150 |
| `sig_list`, `sig_add`, `sig_remove` | `ManageSignatures` | SIG-10--80 |
| `doc_pdfa_check`, `doc_pdfa_convert` | `CheckPdfA`, `ConvertPdfA` | PDA-10--70 |
| `settings_export`, `app_quit`, `author_get`, `author_set`, `language_get`, `language_set`, `settle_get`, `settle_set`, `menu_set { locale, keys, disabled }` (rebuilds the native menu with labels, shortcuts, and disabled commands; event `menu:command` carries a command id to the focused window only) | `ManageSettings` | CFG-60, CFG-65, CFG-100--180 |
| `doc_live_set { doc, on }`, `doc_reload_disk { doc }`, events `doc:reloaded`, `doc:reload_failed`, `doc:conflict`, `synctex:error`, `app:close_requested` | `WatchSource` | LIV-30--100, TAB-200 |

Events emitted by the core and not listed above: `doc:dirty` (`{ doc, dirty }`), `doc:password_required`, `doc:open_failed`, and `ocr:progress`.
`doc:dirty` is the event that reports edit state. The frontend does not receive undo or redo flags.

Planned, not in `main.rs`: `doc_info`, `settings_get`, `settings_set`, `profile_*`, `pages_merge`, and the events `tab:received`, `search:hit`, `doc:changed`.

## 3. Rendering

Decision: pdfium renders bitmaps in Rust. The WebView draws them on `<canvas>`.

| Option | Verdict | Reason |
|---|---|---|
| pdf.js in the WebView (SaiLoR) | Rejected | Two PDF engines would disagree on text, forms, and annotation geometry. pdf.js also needs the file bytes in the WebView. |
| pdfium tiles over IPC JSON | Rejected | Base64 adds 33 % size and JSON parse time. |
| pdfium tiles over the `owl://` custom protocol | **Chosen** | Binary response, no encoding step, cancellable `fetch`. Tile URLs contain `rev`, so a reload never shows stale tiles. |

Details:

1. Tile size 512 × 512 device pixels (`TILE_SIZE` in `src/model/tiles.ts`). Scale = zoom × devicePixelRatio, capped at 16 (`MAX_TILE_SCALE`).
2. Body: two little-endian `u32` values (width, height), then raw RGBA bytes. pdfium renders BGRA, and `as_rgba_bytes` converts the result. The frontend builds `ImageData` and draws it with `putImageData`.
3. M1 spike: measure raw RGBA against PNG (fast compression) and lossless WebP. Pick the fastest that meets REQ-NFR-30.
4. Text layer: `char_at` returns the character index nearest to a point. `text_span` returns the text and line rectangles of an index range. `unit_bounds` returns the word or line around an index. The UI draws transparent spans for the selection.
5. Search runs in Rust through the pdfium text API and returns rectangles.
6. Pages render without JavaScript. Use the non-V8 pdfium build.

### Annotations during editing

Current code: pdfium renders page content and annotations in every tile. Tiles include annotations unless the URL has the `/plain` suffix. Print uses the suffix when the job excludes annotations.
The SVG layer in `src/ui/Page.tsx` draws only the pointer trail of a shape that the user is drawing. It does not draw saved annotations.
Edits change the pdfium document in memory through `PdfEngine` calls, for example `add_markup` and `edit_page`. The saved file contains standard ISO 32000 annotations with `/AP` streams (REQ-ANN-200--270).
Planned: draw editable annotations as an SVG overlay from the domain model. The overlay would not be saved.
Any viewer shows the saved file the same way. The planned conformance tests check this ([testing.md](testing.md#annotation-conformance)).

Planned: the core sets the `Hidden` flag on editable annotations in a copy of the pdfium document, so the overlay replaces them. Editable subtypes would be `Highlight`, `Underline`, `StrikeOut`, `Text`, `FreeText`, `Square`, `Circle`, `Ink`, `Stamp` (signature images), and `Redact`.

UNVERIFIED: a public pdfium-render API to set annotation flags. Fallback: set `/F` with lopdf on a copy of the bytes before pdfium loads them.

## 4. Annotation and document model

Target model. The code does not define these types yet. The engine reads annotations from the PDF objects and keeps the document bytes in `DocEntry` and `Edits`.

```text
Document { id: DocId, rev: u32, source: SourceRef, pages: Vec<PageRef>, annots: Map<AnnotId, Annotation>,
           fields: Map<FieldName, FieldValue>, meta: Metadata, log: EditLog }
PageRef  { origin: DocId, index: u32, rotation: Quarter, blank: Option<Size> }
Annotation { id: AnnotId (PDF /NM, UUID if missing), page: PageKey, kind: Kind, color: Rgb (/C), opacity: f32 (/CA),
             author: String (/T), contents: String (/Contents), created, modified (/M), flags: u32 (/F),
             popup: Option<PopupRect> (/Popup), reply_to: Option<AnnotId> (/IRT), origin: Own | Foreign(ObjRef) }
Kind = Markup { sub: Highlight | Underline | StrikeOut, quads: Vec<Quad> } | Note { at: Point, icon }
     | FreeText { rect, text, font_size, text_color, border } | Shape { sub: Square | Circle, rect, stroke, fill, width }
     | Ink { paths } | SignatureStamp { rect, image: ImageRef }
SignatureField { name: FieldName, page: PageKey, rect, state: Unsigned | Signed { byte_range: [u64; 4], sub_filter, revision: u32 },
                 origin: Own | Foreign(ObjRef) }
```

Rules:

| Rule | Reason |
|---|---|
| Coordinates are PDF user space of the unrotated page | One conversion point in `model` for screen space |
| Foreign annotations keep `ObjRef` and are rewritten only when edited | REQ-ANN-180 |
| `Stamp` with image XObject for signatures | REQ-SIG-110. Other viewers show it. |
| Appearance streams generated by `annowltate-pdf` for every own annotation and every changed field | REQ-ANN-150, ANN-220, FRM-50, FRM-170 |
| Edited foreign annotations keep all keys that the edit does not change | REQ-ANN-180 |
| Form save writes `/V` and `/AP`. It clears `/NeedAppearances` after all fields have `/AP`. | REQ-FRM-190, FRM-200 |
| Signed fields are read only. Their byte ranges must stay a prefix of the saved file. | REQ-SIG-130 |
| FreeText uses a bundled subset font (DejaVu Sans, license check pending) for non-WinAnsi text | REQ-FRM-110 |

## 5. Save strategy

| Edit type | Save mode | Writer |
|---|---|---|
| Annotations in the open document (`PdfEngine::save`) | Full save by pdfium (`save_to_bytes`) | pdfium, then lopdf post-processing in some paths |
| Form values and metadata | Full rewrite | lopdf `save_to` |
| Page operations, merge, split, extract | Full rewrite | lopdf |
| Redaction | Full rewrite, no earlier revisions | lopdf, then a raw byte check in tests |
| PDF/A conversion | Full rewrite to a new file | lopdf, optional Ghostscript |

Every save in `src-tauri` passes the result through `append_update` (`saved_bytes` in `main.rs`). If the source file has no digital signature, `append_update` returns the new bytes unchanged. If the source has a signature, it appends the changes as an incremental update, so earlier bytes stay unchanged.

Current code does not use `IncrementalDocument` for ordinary edits. It uses `IncrementalDocument` only in `append_update`, which lopdf 0.46.0 supports.
pdfium-render does not expose incremental save (`FPDF_INCREMENTAL` is a TODO in `document.rs`). The design therefore relies on lopdf for the incremental update.

If the document has a digital signature, redaction needs confirmation (`signature.rewrite`). Earlier signed bytes stay a prefix of the saved file (REQ-SIG-130).

Atomic write in `annowltate-watch`:

1. Write bytes to `.{name}.owl-{pid}.tmp` in the target folder.
2. Copy the permission bits of the old file.
3. Call `File::sync_all` and close the file.
4. Rename over the target. On Windows `std::fs::rename` uses `MoveFileExW` with replace.
5. On Unix, open the folder and call `sync_all`.
6. On Windows, if rename fails with a sharing or access error, retry with backoff for 2 s (REQ-PLT-100).
7. Record the own write, so the watcher ignores it (REQ-LIV-120). `FileWatch::mark_own_write` stores the blake3 hash. `App.own_writes` stores a fingerprint that the watch callback checks.

Caution: rename replaces the inode. Hard links, macOS Finder tags, and Windows ACL changes on the old file are lost. [ASSUMPTIONS.md](../../ASSUMPTIONS.md) records this.

## 6. Reload detection

| Step | Action |
|---|---|
| Watch | `notify` watcher on the parent folder, non-recursive. Filter by file name. This catches in-place writes and rename-replace. |
| Debounce | `notify-debouncer-full` with the settle interval (default 300 ms) |
| Read | `FsSource::read_all` reads the whole file. The code does not compare `len` or `mtime`. |
| Check | Header `%PDF-` and `%%EOF` in the last 1024 bytes (`looks_like_pdf`). If the check fails, the code retries the read up to 10 times at 200 ms intervals, then waits for the next event. |
| Hash | `blake3` of the bytes. Equal to the last hash (the current content or an own write): stop (REQ-LIV-90, 120). Own writes call `FileWatch::mark_own_write`. |
| Dirty | If the document has unsaved edits, do not swap. Emit `doc:conflict` (REQ-LIV-100). |
| Swap | Reopen the document with the new bytes and a new `rev`. Emit `doc:reloaded`. The frontend keeps view state (REQ-LIV-50, 60). |
| Fail | If pdfium cannot open the new bytes, keep the old document and emit `doc:reload_failed` with the error code. |
| Live off | `doc_live_set` turns watching off per document. Turning it on checks the file once (REQ-LIV-110). |
| Fallback | If the OS watcher fails to start, read and hash the file every 1 s (REQ-LIV-130). |

Planned: compare `len` and `mtime` before the read, and wait when the file changes during a read.

Documents live in memory as `Arc<[u8]>`. pdfium loads a `Vec<u8>` with `load_pdf_from_byte_vec`. That `Vec` comes from `to_vec()`, or from `forms::display_appearances` when it returns output. No file handle stays open (REQ-LIV-10).
Assumption to verify in M1: a directory watch on Windows does not block writes, renames, or deletes of files in that folder.

## 7. Threading

| Thread | Owns | Notes |
|---|---|---|
| Main (Tauri) | Windows, menus, dialogs | Never blocks on PDF work |
| Tauri async runtime | Async IPC handlers | Blocking work goes to `tauri::async_runtime::spawn_blocking` (for example `doc_open`) |
| Render actor (1 OS thread, `pdfium-actor`) | `Pdfium` and all loaded documents | pdfium-render `thread_safe` uses a global mutex. One owner thread avoids lock contention. Requests run in arrival order from an `mpsc` channel. Planned: priority queue (visible tiles, then prefetch, then thumbnails) and viewport generations, so old requests drop. |
| Watcher | `notify` debouncer thread | Calls the change handler in `FileWatch` |
| OCR run | One blocking task per `doc_ocr` call. Pages run in order. Each page starts one `tesseract` process. No worker pool exists. | Gets 300 dpi bitmaps from the render actor (REQ-OCR-80) |

Planned: if the render actor panics, the core restarts it and reloads documents from their in-memory bytes. No restart code exists yet.

## 8. Caching

The code has no tile, thumbnail, or text cache. The rows marked Planned are not built.

| Cache | Status | Where | Budget | Key |
|---|---|---|---|---|
| Open documents | Built | Render actor, `HashMap<DocId, PdfDocument>` | Clean handles: 8 (see below). Documents with unsaved page rotation are not counted. | `DocId` |
| Tile bitmaps | Planned | Frontend LRU of `ImageBitmap` | 256 MB per window. Background tabs drop first (REQ-TAB-190). | URL (contains `rev`) |
| Thumbnails | Planned | Frontend LRU | 64 MB | `doc`, `rev`, `page` |
| Text layers | Planned | Rust, per document | Unbounded per `rev`, dropped on reload | `page` |
| Background document handles | Built | Render actor | Pdfium handles of clean documents beyond the 8 most recently used close (REQ-TAB-190). Their bytes stay. Documents with unsaved page rotation never close. | `DocId` |

The frontend mounts tiles and page overlays only for pages within two screens of the viewport. The same rule applies to sidebar thumbnails (`useNearPages` in `src/ui/`). The current page is always mounted. Every page keeps its page element and its hidden text (REQ-NFR-310).

No Rust tile cache. pdfium renders one tile in tens of milliseconds (estimate, UNVERIFIED). Add a cache only if benchmarks miss REQ-NFR-30.

## 9. Undo and redo

Current code: `Edits` in `src-tauri/src/edits.rs` keeps byte snapshots, not commands. It has an undo stack and a redo stack, each limited to `UNDO_MAX` = 10 snapshots. `Edits::record` also drops the oldest snapshots while the undo stack holds more than `UNDO_MAX_BYTES` = 256 MB. The newest snapshot always stays.

1. `Edits::record` stores the bytes before each change. A new change clears the redo stack.
2. The core is the single source of truth. It emits `doc:dirty` with `{ doc, dirty }` after each change.
3. `dirty` = the current snapshot position differs from the saved position (`mark_saved`).
4. Save keeps the stacks. Undo after save makes the document dirty again.
5. `doc_pdfa_convert`, merge, split, and extract write new files. They are not in the undo stack.
6. `doc_redact` changes the open document in one step for all pages and records the bytes before redaction. Undo restores the unredacted bytes.

Planned: an `EditLog` in `annowltate-domain` with `apply` and `invert` commands and a limit of 200 steps. The undo property test in [testing.md](testing.md#property-tests) depends on that design.

## 10. Security

| Control | Design | Requirement |
|---|---|---|
| Path authorization | `App.authorized` holds the paths the user picked or passed in this session. `require_authorized` also accepts recent-files entries, session tabs, last-session tabs, and saved-group tabs. `write_new` checks the grant before each write. The WebView sends a `DocId`. | NFR-120 |
| Editor command | The core starts the editor with `std::process::Command` and no shell. `%f`, `%l`, and `%c` are replaced in each argument. `%f` is the TeX source file that inverse search found. For inverse search, the WebView sends only `DocId` and a point. `synctex_editor_set` gets the command from the WebView. If the command is new and not empty, the core shows a native dialog with the full command line before it saves it. If the user declines, the command returns `synctex.editor_declined`. The dialog text comes from the core locale files. The WebView selects only the locale. | SYN-80 |
| No paths from the WebView | The frontend holds `DocId` tokens. Signatures are addressed by list index (`sig_remove { index }`). | NFR-120 |
| Capabilities | One capability file, `default`, for the `main`, `doc-*`, and `win-*` windows. It grants core event, window, and app defaults, window title, close and fullscreen, `updater:default`, and `process:allow-restart`. It grants no `fs`, `shell`, `opener`, or `dialog` permission to the WebView. | NFR-140 |
| Links | `open_uri` checks the scheme in Rust (`http://`, `https://`, `mailto:`, case-insensitive) | VIW-270 |
| Protocol | `owl://` serves tiles by `DocId` and `rev`. Rejects a scale outside 0.05--16 with 400, a stale `rev` or unknown document with 410, and a page outside the document with 404. | NFR-120 |
| CSP | In `tauri.conf.json` `app.security.csp` (SaiLoR uses a meta tag): `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src ipc: http://ipc.localhost owl: http://owl.localhost; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'` | NFR-130 |
| Hardening | `freezePrototype: true`, `withGlobalTauri: false`, no remote URLs | NFR-130 |
| Document code | Non-V8 pdfium build. No form JavaScript. PDF/A conversion removes JavaScript and launch actions and reports them (REQ-PDA-50). | NFR-100, 110 |
| Updates | minisign updater key. Release job rejects a placeholder key (SaiLoR pattern). | NFR-160 |
| OCR downloads | HTTPS only, host allow-list checked again on each redirect, SHA-256 checked before install, size cap, archive paths and links checked, staged install. The pinned manifest is compiled into the app. | REQ-OCR-120 |

## 11. Error model

| Level | Form |
|---|---|
| Crates | `thiserror` enum per crate |
| Domain | `DomainError` with a stable code, for example `pdf.password_required`, `file.not_authorized`, `pdfa.blocked`. `pdfa.blocked` carries a list of reasons in its params, such as `font_not_embedded`. Codes match `^[a-z]+\.[a-z]+(_[a-z]+)*$`: a namespace, a dot, then snake_case words. `DomainError::code()` defines the strings |
| IPC | `{ code, detail }`. `code` is a `&'static str` from `DomainError::code()` or an IPC-only code such as `dialog.failed`. `detail` is technical text for the details view. The frontend fills placeholders in its own text. The IPC error has no `params` field. |
| Frontend | zod parses the error. For open errors, `openReasonKey(code)` in `src/model/open.ts` returns `open.<code>` when `en.json` has that key. Otherwise it returns `open.other`. Other codes have no UI mapping yet. `src/locales/locales.test.ts` checks that `de.json` and `en.json` have the same keys and placeholders. It does not check error codes. |
| Panics | Planned: no panic crosses FFI or IPC, with `catch_unwind` in the render actor and OCR workers. Production code has no `catch_unwind`. `crates/pdf/src/robust.rs` uses it in a test that feeds damaged PDFs to the engine. |
| Logs | Planned: `tauri-plugin-log` to the app log folder. No document content in logs. The plugin is not a dependency yet. |

## 12. Boundary enforcement

All checks run in CI and fail the build.

| Check | Tool | Rule |
|---|---|---|
| Crate edges | `scripts/arch/c4.mjs` with `cargo metadata` | Every workspace edge is in `architecture/model.yaml` `allowed` |
| Domain purity | same script | `annowltate-domain` external dependencies are a subset of `[serde, thiserror]` |
| Single file access point | `clippy.toml` `disallowed-methods` for the `std::fs` functions read, read_to_string, write, copy, rename, remove_file, remove_dir, remove_dir_all, create_dir, create_dir_all, read_dir, metadata, canonicalize, set_permissions, `File::open`, `File::create`, `File::options`, `OpenOptions::open`, and `Path::exists`, `is_file`, `is_dir` | Production code allows them only in `annowltate-watch`, with `#[allow(clippy::disallowed_methods)]` (REQ-LIV-10). Test modules in `annowltate-pdf` and `annowltate-ocr` also allow them. No `io` module exists |
| Lints | `scripts/ci/rust.sh`: `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` | Warnings fail the build |
| Licenses, bans, sources, advisories | `cargo-deny` | Allow list in [ci-cd.md](ci-cd.md#license-gate) |
| Frontend layers | same script | Every import between `src/` folders is in `architecture/model.yaml` `allowed`. The script reads `../<folder>/` imports of non-test files. |
| Tauri imports | same script | Non-test files outside `src/platform` do not import `@tauri-apps/*` |

Planned, not installed: `dependency-cruiser` (cycle check and root export rules) and ESLint with `typescript-eslint` and `react-hooks`.

Not used: `eslint-plugin-boundaries` would duplicate the layer check. `cargo-modules` adds nothing while each crate has one layer. Add it if `annowltate-pdf` grows internal layers.

## 14. Tabs and windows

Every window is one WebView with its own `state`. The core holds documents by `DocId` and does not know tabs.

| Part | Where | Content |
|---|---|---|
| Tab model | `model/tabs.ts` | Pure functions on `{ tabs, groups, active, closed }`. `Tab { id, title, name?, groupId?, pinned? }`. `TabGroup { id, name, color, collapsed }`. Page and zoom live in the view state, not in `Tab`. Unit tests cover REQ-TAB-30--120. |
| Tab store | `state/store.ts` | zustand store per window. Tabs are fields of the store. Calls `session_save` on change, debounced by 500 ms. |
| Document registry | `src-tauri` (`App.docs`) | `DocId` to `DocEntry { rev, name, path, password, watch }`. Edit snapshots live in `App.edits` (type `Edits`). There are no reference counts. Opening an open path reuses the existing `DocId` (REQ-TAB-30, REQ-TAB-210). The check and the open run under the `App.opening` lock, so one path opens once. |
| Watcher | `annowltate-watch` | One `FileWatch` per `DocId` (`DocEntry.watch`), not per tab. |
| Detach | `tab_detach` in `main.rs` creates a WebView window per `DocId`. `tab_move` hands a detached document back to the main window. Planned: `tab:received`, which would send view state to the new window. Edits and undo stay in the core, so nothing is copied. |
| Session | `annowltate-domain` (`Session`), `annowltate-watch` (`JsonSettings`) | The `session` field of `settings.json` holds tabs, groups, the index of the active tab, and paths. It has no window data. The core sets the paths. |

Background tabs load lazily on restore (REQ-TAB-180) through `tab_load`. Planned: the render actor serves the active tab of the focused window first.

## 15. Print

Current code: `app_print` calls `WebviewWindow::print()`. No print file is built and no `annowltate-print` crate exists. The design below is planned.

Decision: print a temporary flattened PDF through native OS code. The WebView print path is the fallback.

1. `PrintDocument` builds the print file: lopdf writes the current edits to bytes in memory, pdfium flattens annotations and form fields, and the result goes to a temporary file in the OS temp folder.
2. `Printer` shows the native dialog and prints the file. The dialog owns printer, page range, copies, scale, and duplex.
3. The core deletes the print file after the job is queued and at exit.

| OS | Module | Method |
|---|---|---|
| macOS | `annowltate-print::macos` | PDFKit `PDFDocument` from the print file, `printOperationForPrintInfo:scalingMode:autoRotate:`, run modal for the window. Vector output. |
| Windows | `annowltate-print::windows` | `PrintDlgEx`, then pdfium renders each page as a bitmap at printer resolution in bands and sends it to the printer `HDC`. Raster output. |
| Linux | `annowltate-print::linux` | `gtk::PrintOperation` shows the GTK print dialog. Its `draw-page` handler paints pdfium bitmaps at printer resolution on the cairo context. Raster output. |
| Fallback | `src-tauri` | wry `WebView::print()` on a print-only page of tile images. One code path, raster output, less control over page range. |

Estimate: 300--500 lines per OS module (UNVERIFIED). The M2 spike confirms each OS path ([roadmap.md](roadmap.md#m2-navigation-tabs-and-view-modes)).

## 16. SyncTeX

| Step | Forward search | Inverse search |
|---|---|---|
| Input | CLI `--synctex-forward tex:line:col pdf`, also through `tauri-plugin-single-instance` | Ctrl or Cmd click, `synctex_inverse { doc, page, x, y }` |
| Read | `SourceFiles` reads `<name>.synctex.gz` or `<name>.synctex` next to the PDF and closes it | same |
| Query | `SourceMap::forward(data, pdf_dir, source, line)` returns `SyncTarget` (page and boxes), or `None` | `SourceMap::inverse(data, pdf_dir, page, x, y)` returns `SourceLocation` (file, line, column), or `None` |
| Result | Open or activate the tab. Emit `synctex:target`. | Start the editor command from the settings |

Planned: cache the parsed map per `DocId` and `rev`, and drop it on a live reload (REQ-SYN-120). The code parses the bytes on each query and has no cache. `SourceMap` takes bytes, so the rule "file access only in `annowltate-watch`" holds.

## 17. Signature extension point

PAdES signing is out of scope for v1. These parts keep it possible without a redesign.

| Part | v1 content | Later PAdES crate |
|---|---|---|
| `SignatureField` in the model | Planned. No type exists. Current code detects a signature with `has_digital_signature` (`/ByteRange` and `/Contents`). | Fill `Signed` from the CMS data |
| Port `SignatureProvider` in the domain | Planned. The trait does not exist yet. Intended signature: `fn sign(&self, signed_bytes: &[&[u8]], field: &SignatureField) -> Result<Vec<u8>, DomainError>`, returns DER CMS | Implements it with a CMS library and a key store |
| Incremental update | Current code: `append_update` (`crates/pdf/src/meta.rs`) appends the changed objects of an edited file to the signed bytes. The planned name `PdfWriter::save_incremental` is not used. | Writes a `/Sig` dictionary with a fixed-size `/Contents` placeholder and a fixed-width `/ByteRange`, patches `/ByteRange`, calls the provider, writes the hex CMS into the placeholder |
| Save check | Earlier signed byte ranges stay a prefix of the output (REQ-SIG-130) | Same check for the new signature |

UNVERIFIED: lopdf `IncrementalDocument` reports object offsets. Fallback: find the unique placeholder by a byte search after the write.

## 18. Logo

The logo files are `assets/logo.svg` and `assets/logo-mark.svg`. Icons for the bundles are generated from `logo-mark.svg` with `tauri icon` in M0.
