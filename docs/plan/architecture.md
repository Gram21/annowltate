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
| `annowltate-domain` | Entities, edit commands, undo log, use cases, port traits (including `SignatureProvider` without an implementation in v1), error codes, document registry by `DocId` | `serde`, `thiserror` | Every other crate, `tauri`, any FFI crate |
| `annowltate-pdf` | Ports `PdfEngine` (pdfium-render) and `PdfWriter` (lopdf). Appearance streams, byte-range-aware incremental save, redaction, PDF/A fix-up, print file | `pdfium-render`, `lopdf` | Other adapters, `tauri` |
| `annowltate-watch` | Ports `SourceFiles` (read-and-close, change detection) and `SettingsStore` (`JsonSettings`: `settings.json` with recent files, session, allowed domains, signatures, SyncTeX editor). Atomic write. `ComponentStore` for the on-demand OCR components (SHA-256 check, safe unpack, staged install). The only crate that opens files. | `notify`, `notify-debouncer-full`, `blake3`, `sha2`, `tar`, `flate2` | Other adapters, `tauri` |
| `annowltate-ocr` | Port `Ocr`: bitmap in, words with boxes out | Tesseract CLI, `TesseractCli` ([technology-choices.md](technology-choices.md#hard-features)) | Other adapters, `tauri` |
| `annowltate-sign` (planned, no crate yet) | Port `SignatureCleaner`: background removal, crop, recolor | `image`, `imageproc` | Other adapters, `tauri` |
| `annowltate-synctex` | Port `SourceMap`: SyncTeX bytes in, forward and inverse queries out | SyncTeX parser ([technology-choices.md](technology-choices.md#synctex)), `flate2` | Other adapters, `tauri` |
| `annowltate-print` (planned, no crate yet) | Port `Printer`: show the native print dialog and print a print file. One module per OS behind `cfg(target_os)` | `objc2-pdf-kit` (macOS), `windows` (Windows), `gtk` (Linux) ([technology-choices.md](technology-choices.md#print)) | Other adapters |
| `src-tauri` (package `annowltate`) | Composition root. Tauri setup, IPC handlers, `owl://` protocol, menu, authz session, actor wiring, CLI parse, editor process start | all crates, `tauri`, plugins | Nothing above it |

Use cases live in `annowltate-domain::usecase`. They call ports only. Tests run them with in-memory fakes.
A later PAdES crate (for example `annowltate-pades`) implements `SignatureProvider` and needs no change in other crates ([section 17](#17-signature-extension-point)).

### Frontend layers (`src/`)

| Layer | Content | May import |
|---|---|---|
| `model` | Types, zod schemas, pure functions: page layout, zoom math, history, command registry | nothing |
| `platform` | The only code that imports `@tauri-apps/*`. IPC calls, event subscriptions, tile fetches | `model` |
| `state` | zustand stores per window: tabs and groups, document per tab, view per tab, tools, settings | `platform`, `model` |
| `ui` | React components. No IPC | `state`, `model` |

The HTML file sets `<html lang="en">` as a static default. At runtime, `src/ui/App.tsx` sets `document.documentElement.lang` to the active locale.

## 2. IPC mapped to use cases

Command names use `snake_case` like SaiLoR. The frontend never sends a file path for reading or writing. It sends a `DocId` (random 128-bit token) or asks the core to show a native dialog.

| IPC command or event | Use case | Requirements |
|---|---|---|
| `doc_open` (no argument: the core shows the dialog) and `doc_unlock { doc, password }` return no value. If the file is already open, the core reuses its `DocId`. The core then emits `doc:opened` and `doc:focus`. The frontend reads the `DocId` from the event. | `OpenDocument` | VIW-10--80, LIV-10, TAB-10, TAB-30, TAB-210 |
| `doc_close { doc }` (asks to save if dirty, then unloads the document), `tab_reopen`, `recent_list`, `recent_open`, `tab_load { doc }` (loads a deferred tab), `tab_relocate { doc }` (picks a new file for a deferred tab), `tab_detach { doc }` (opens the document in a new window), `tab_adopt { doc }` (reopens the document in the calling window and returns `DocInfo`) | `CloseDocument`, `OpenDocument` | PLT-120, TAB-40, TAB-120, TAB-130 |
| `session_save { session }`, `session_start_get`, `session_start_set { mode }`, `session_ask_pending`, `session_restore_last` (returns the last session to reopen), `app_ready` (returns the session to restore) | `ManageSession` | TAB-160--180 |
| `doc_view`, `doc_set_view` (page and zoom of a document) | `ManageSession` | TAB-160--180 |
| `doc_outline`, `doc_links`, `doc_metadata`, `doc_properties`, `doc_xmp`, `doc_signed` | `DescribeDocument` | VIW-100, VIW-220--300, MET-10--30, MET-70 |
| `owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}` | `RenderTile` | VIW-90, VIW-140, NFR-30 |
| `doc_text_rects { doc, page, region }`: one rectangle per text line in a region. `doc_text_span { doc, page, start, end }`, `doc_char_at { doc, page, point }`, `doc_unit_bounds { doc, page, index, unit }`, `doc_markup_rects` | `ExtractText` | VIW-310, ANN-10--30, PGE-210 |
| `doc_search { doc, query }` | `SearchText` | VIW-320, PGE-220 |
| `open_uri` (the core checks the scheme) | `OpenLink` | VIW-250--270 |
| `doc_markup`, `doc_annotate`, `doc_annotations`, `doc_annotation_move`, `doc_annotation_resize`, `doc_annotation_style`, `doc_annotation_contents`, `doc_annotation_reply`, `doc_annotation_delete`, `doc_annotation_remove`, `doc_place_signature` | `ApplyEdit` | ANN, SIG-90--110, MET-40 |
| `doc_form_fields`, `doc_form_set`, `doc_form_reset`, `doc_form_flatten` | `ApplyEdit` | FRM |
| `doc_set_metadata` | `ApplyEdit` | MET-40, MET-50 |
| `doc_page_edit`, `doc_pages_delete`, `doc_pages_move`, `doc_pages_insert_blank`, `doc_pages_insert_files`, `files_merge` (the core shows a file dialog and opens the merged PDF) | `ApplyEdit` | PGE-10--140 |
| `app_print_ask`, `app_print` | `PrintDocument` | VIW-360--380 |
| `synctex_inverse { doc, page, x, y }`, `synctex_editor_get`, `synctex_editor_set` | `InverseSearch` | SYN-50--80, SYN-100--130 |
| CLI `--synctex-forward` and second-instance argv, event `synctex:target { doc, page, rects }` | `ForwardSearch` | SYN-10--40, SYN-90--130 |
| `doc_undo`, `doc_redo` | `Undo`, `Redo` | ANN-190, FRM-180, PGE-140 |
| `doc_save`, `doc_save_as` | `SaveDocument` | PLT-70--100, SIG-130, MET-50--60 |
| `doc_redact { doc, pages: [{ page, rects }], sanitize, confirmed, fill }`, `fill` is RGB 0--255, black by default: one call for all marked pages. Marks live in the UI store, not in core state (ANN-270). Returns `{ raster_pages }`. | `ApplyRedaction` | PGE-240--310 |
| `doc_pages_extract`, `doc_pages_split` | `ExtractPages`, `SplitFile` | PGE-70--100 |
| `doc_ocr`, `ocr_cancel`, `ocr_languages` | `RunOcr` | OCR-10--100 |
| `components_status`, `components_install`, `components_remove`, `components_cancel`; event `ocr:component_progress` | `ManageComponents` | OCR-110--150 |
| `sig_list`, `sig_add`, `sig_remove` | `ManageSignatures` | SIG-10--80 |
| `doc_pdfa_check`, `doc_pdfa_convert` | `CheckPdfA`, `ConvertPdfA` | PDA-10--70 |
| `settings_export`, `app_quit`, `author_get`, `author_set`, `language_get`, `language_set`, `settle_get`, `settle_set`, `menu_language_set { locale }` (rebuilds the native menu; event `menu:command` carries a command id to the focused window) | `ManageSettings` | CFG-60, CFG-100--180 |
| `doc_live_set { doc, on }`, `doc_reload_disk { doc }`, events `doc:reloaded`, `doc:reload_failed`, `doc:conflict`, `synctex:error`, `app:close_requested` | `WatchSource` | LIV-30--100, TAB-200 |

Planned, not in `main.rs`: `window_open`, `tab_transfer`, `doc_info`, `settings_get`, `settings_set`, `profile_*`, `pages_merge`, and the events `tab:received`, `search:hit`, `doc:changed`.

## 3. Rendering

Decision: pdfium renders bitmaps in Rust. The WebView draws them on `<canvas>`.

| Option | Verdict | Reason |
|---|---|---|
| pdf.js in the WebView (SaiLoR) | Rejected | Two PDF engines would disagree on text, forms, and annotation geometry. pdf.js also needs the file bytes in the WebView. |
| pdfium tiles over IPC JSON | Rejected | Base64 adds 33 % size and JSON parse time. |
| pdfium tiles over the `owl://` custom protocol | **Chosen** | Binary response, no encoding step, cancellable `fetch`. Tile URLs contain `rev`, so a reload never shows stale tiles. |

Details:

1. Tile size 512 × 512 device pixels. Scale = zoom × devicePixelRatio, capped at 16.
2. Body: raw RGBA (pdfium-render reverses BGRA during render). The frontend builds `ImageData` and calls `createImageBitmap`.
3. M1 spike: measure raw RGBA against PNG (fast compression) and lossless WebP. Pick the fastest that meets REQ-NFR-30.
4. Text layer: `char_at` returns the character index nearest to a point. `text_span` returns the text and line rectangles of an index range. `unit_bounds` returns the word or line around an index. The UI draws transparent spans for the selection.
5. Search runs in Rust through the pdfium text API and returns rectangles.
6. Pages render without JavaScript. Use the non-V8 pdfium build.

### Annotations during editing

pdfium renders page content and annotations that the app cannot edit.
The UI draws editable annotations as SVG from the domain model.
The SVG overlay is UI only. The saved file contains standard ISO 32000 annotations with `/AP` streams and no overlay state (REQ-ANN-200--270).
Any viewer, and pdfium without the overlay, shows the saved file the same way. The planned conformance tests check this ([testing.md](testing.md#annotation-conformance)).

1. On load, the core sets the `Hidden` flag on editable annotations in the pdfium in-memory copy only. Editable subtypes: `Highlight`, `Underline`, `StrikeOut`, `Text`, `FreeText`, `Square`, `Circle`, `Ink`, `Stamp` (signature images), `Redact`.
2. Unsaved edits never reach pdfium. Page operations change the page list only, so tiles still come from the source page (rotation via CSS transform).
3. Save writes the edits with lopdf and reloads pdfium from the new bytes.

UNVERIFIED: a public pdfium-render API to set annotation flags. Fallback: set `/F` with lopdf on a copy of the bytes before pdfium loads them.

## 4. Annotation and document model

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
| Annotations, form values, metadata, signature stamps, OCR text layer | Incremental save | lopdf `IncrementalDocument` (VERIFIED in lopdf 0.46.0) |
| Page operations, merge, split, extract | Full rewrite | lopdf with `prune_objects` |
| Redaction | Full rewrite, no earlier revisions | lopdf, then a raw byte check in tests |
| PDF/A conversion | Full rewrite to a new file | lopdf |

pdfium-render does not expose incremental save (`FPDF_INCREMENTAL` is a TODO in `document.rs`). pdfium writes nothing in this design.

If the document has a digital signature, only incremental saves are allowed without a warning (REQ-SIG-130).

Atomic write in `annowltate-watch`:

1. Write bytes to `.{name}.owl-{pid}-{rand}.tmp` in the target folder.
2. Copy the permission bits of the old file.
3. Call `File::sync_all` and close the file.
4. Rename over the target. On Windows `std::fs::rename` uses `MoveFileExW` with replace.
5. On Unix, open the folder and call `sync_all`.
6. On Windows, if rename fails with a sharing or access error, retry with backoff for 2 s (REQ-PLT-100).
7. Store `(len, mtime, blake3)` of the written bytes as the own-write stamp (REQ-LIV-120).

Caution: rename replaces the inode. Hard links, macOS Finder tags, and Windows ACL changes on the old file are lost. [ASSUMPTIONS.md](../../ASSUMPTIONS.md) records this.

## 6. Reload detection

| Step | Action |
|---|---|
| Watch | `notify` watcher on the parent folder, non-recursive. Filter by file name. This catches in-place writes and rename-replace. |
| Debounce | `notify-debouncer-full` with the settle interval (default 300 ms) |
| Stat | Compare `len` and `mtime` with the last stamp. Equal: stop. |
| Read | Open, read all bytes, close. Stat again. Changed during read: wait for the next event. |
| Hash | `blake3` of the bytes. Equal to the current or own-write hash: update stamp, stop (REQ-LIV-90, 120). |
| Check | Header `%PDF-`, `%%EOF` in the last 1024 bytes, pdfium load succeeds |
| Swap | New `rev`. Emit `doc:reloaded`. The frontend keeps view state (REQ-LIV-50, 60). |
| Fail | Keep the good version. Emit `doc:reload_failed`. The check retries up to 10 times at 200 ms intervals. Then it waits for the next event. |
| Dirty | Do not swap. Emit `doc:conflict` (REQ-LIV-100). |
| Fallback | If the watcher fails to start, poll `stat` every 1 s (REQ-LIV-130). |

Documents live in memory as `Arc<[u8]>`. pdfium loads a `Vec<u8>` with `load_pdf_from_byte_vec`. That `Vec` comes from `to_vec()`, or from `forms::display_appearances` when it returns output. No file handle stays open (REQ-LIV-10).
Assumption to verify in M1: a directory watch on Windows does not block writes, renames, or deletes of files in that folder.

## 7. Threading

| Thread | Owns | Notes |
|---|---|---|
| Main (Tauri) | Windows, menus, dialogs | Never blocks on PDF work |
| Tokio runtime | Async IPC handlers, use case orchestration | Blocking work goes to `spawn_blocking` |
| Render actor (1 OS thread) | `Pdfium` and all loaded documents | pdfium-render `thread_safe` uses a global mutex. One owner thread avoids lock contention. Priority queue: visible tiles, then prefetch, then thumbnails. Requests carry a viewport generation. Old generations drop. |
| Watcher | `notify` internal thread | Sends to a tokio channel |
| OCR run | One blocking task per `doc_ocr` call. Pages run in order. Each page starts one `tesseract` process. No worker pool exists. | Gets 300 dpi bitmaps from the render actor (REQ-OCR-80) |

If the render actor panics, the core catches it, restarts the actor, and reloads documents from their in-memory bytes.

## 8. Caching

The code has no cache yet. The rows marked Planned are not built.

| Cache | Status | Where | Budget | Key |
|---|---|---|---|---|
| Open documents | Built | Render actor, `HashMap<DocId, PdfDocument>` | No limit is enforced. | `DocId` |
| Tile bitmaps | Planned | Frontend LRU of `ImageBitmap` | 256 MB per window. Background tabs drop first (REQ-TAB-190). | URL (contains `rev`) |
| Thumbnails | Planned | Frontend LRU | 64 MB | `doc`, `rev`, `page` |
| Text layers | Planned | Rust, per document | Unbounded per `rev`, dropped on reload | `page` |
| Background document handles | Planned | Render actor | Pdfium handles of the 8 least recently used background documents close. Their bytes stay. | `DocId` |

No Rust tile cache. pdfium renders one tile in tens of milliseconds (estimate, UNVERIFIED). Add a cache only if benchmarks miss REQ-NFR-30.

## 9. Undo and redo

1. `EditLog` in `annowltate-domain` holds commands with `apply` and `invert`. Limit 200 steps.
2. The log is the single source of truth. The frontend mirrors `canUndo`, `canRedo`, and `dirty` from the `doc:changed` event.
3. `dirty` = log position differs from the saved position.
4. Save keeps the log. Undo after save makes the document dirty again.
5. `doc_pdfa_convert`, merge, split, and extract write new files. They are not in the log.
6. `doc_redact` changes the open document in one step for all pages and records the bytes before redaction in the log. Undo restores the unredacted bytes. A failed page stops the call before any change is recorded.

## 10. Security

| Control | Design | Requirement |
|---|---|---|
| Path authorization | The granted set lives in `App.authorized`. `require_authorized` checks them with recent-files entries and saved session tabs before any read or write of a user path. Each dialog or argument path is granted before it is read or written. `write_new` checks the grant for every new file. The WebView sends a `DocId`. | NFR-120 |
| Editor command | The core starts the editor with `std::process::Command` and no shell. `%f` is the absolute path of an existing file, so it never starts with `-`. The WebView sends only `DocId` and a point. | SYN-80 |
| No paths from the WebView | Frontend holds `DocId`, `LinkId`, `SignatureId` tokens | NFR-120 |
| Capabilities | One capability file. Only app commands, `dialog`, `updater`. No `fs`, no `shell`, no `opener` in the WebView. | NFR-140 |
| Links | `link_open` checks the scheme in Rust (`http`, `https`, `mailto`) | VIW-270 |
| Protocol | `owl://` serves tiles by `DocId` only. Rejects scale above 16 and tile size above 1024. | NFR-120 |
| CSP | In `tauri.conf.json` `app.security.csp` (SaiLoR uses a meta tag): `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src ipc: http://ipc.localhost owl: http://owl.localhost; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'` | NFR-130 |
| Hardening | `freezePrototype: true`, `withGlobalTauri: false`, no remote URLs | NFR-130 |
| Document code | Non-V8 pdfium build. No form JavaScript. Launch actions ignored. | NFR-100, 110 |
| Updates | minisign updater key. Release job rejects a placeholder key (SaiLoR pattern). | NFR-160 |
| OCR downloads | HTTPS only, host allow-list checked again on each redirect, SHA-256 checked before install, size cap, archive paths and links checked, staged install. The pinned manifest is compiled into the app. | REQ-OCR-120 |

## 11. Error model

| Level | Form |
|---|---|
| Crates | `thiserror` enum per crate |
| Domain | `DomainError` with a stable code, for example `pdf.password_required`, `file.not_authorized`, `pdfa.font_not_embedded`. Codes match `^[a-z]+\.[a-z]+(_[a-z]+)*$`: a namespace, a dot, then snake_case words. `DomainError::code()` defines the strings |
| IPC | `{ code, params, detail? }`. `params` fill i18n placeholders. `detail` is technical text for the details view. |
| Frontend | zod parses the error. For open errors, `openReasonKey(code)` in `src/model/open.ts` returns `open.<code>` when `en.json` has that key. Otherwise it returns `open.other`. Other codes have no UI mapping yet. `src/locales/locales.test.ts` checks that `de.json` and `en.json` have the same keys and placeholders. It does not check error codes. |
| Panics | No panic crosses FFI or IPC. `catch_unwind` in the render actor and OCR workers. |
| Logs | `tauri-plugin-log` to the app log folder. No document content in logs. |

## 12. Boundary enforcement

All checks run in CI and fail the build.

| Check | Tool | Rule |
|---|---|---|
| Crate edges | `scripts/arch/c4.mjs` with `cargo metadata` | Every workspace edge is in `architecture/model.yaml` `allowed` |
| Domain purity | same script | `annowltate-domain` external dependencies are a subset of `[serde, thiserror]` |
| Single file access point | `clippy.toml` `disallowed-methods` for `std::fs` read, write, copy, rename, remove, create_dir, read_dir, metadata, canonicalize, set_permissions, and `File::open`, `File::create`, `File::options`, `OpenOptions::open` | Allowed only in `annowltate-watch` with `#[allow(clippy::disallowed_methods)]` (REQ-LIV-10). No `io` module exists |
| Lints | `cargo clippy --workspace -- -D warnings` | as SaiLoR |
| Licenses, bans, sources, advisories | `cargo-deny` | Allow list in [ci-cd.md](ci-cd.md#license-gate) |
| Frontend layers | same script | Every import between `src/` folders is in `architecture/model.yaml` `allowed`. The script reads `../<folder>/` imports of non-test files. |
| Tauri imports | same script | Non-test files outside `src/platform` do not import `@tauri-apps/*` |

Planned, not installed: `dependency-cruiser` (cycle check and root export rules) and ESLint with `typescript-eslint` and `react-hooks`.

Not used: `eslint-plugin-boundaries` would duplicate the layer check. `cargo-modules` adds nothing while each crate has one layer. Add it if `annowltate-pdf` grows internal layers.

## 14. Tabs and windows

Every window is one WebView with its own `state`. The core holds documents by `DocId` and does not know tabs.

| Part | Where | Content |
|---|---|---|
| Tab model | `model/tabs.ts` | Pure functions on `{ tabs, groups, active, closed }`. `Tab { id, title, groupId?, pinned? }`. `TabGroup { id, name, color, collapsed }`. Page and zoom live in the view state, not in `Tab`. Unit tests cover REQ-TAB-30--120. |
| Tab store | `state/store.ts` | zustand store per window. Tabs are fields of the store. Calls `session_save` on change, debounced by 500 ms. |
| Document registry | `src-tauri` (`App.docs`) | `DocId` to `DocEntry { rev, name, path, password, watch }`. Edit logs live in `App.edits`. There are no reference counts. Opening an open path reuses the existing `DocId` (REQ-TAB-30, REQ-TAB-210). The check and the open run under the `App.opening` lock, so one path opens once. |
| Watcher | `annowltate-watch` | One subscription per `DocId`, not per tab. Events go to each window that has a tab of the document. |
| Detach | `tab_detach` in `main.rs` creates a WebView window per `DocId`. Planned: `window_open` and `tab:received`, which would send view state to the new window. Edits and undo stay in the core, so nothing is copied. |
| Session | `annowltate-domain` (`Session`), `annowltate-watch` (`JsonSettings`) | The `session` field of `settings.json` holds tabs, groups, the active tab, and paths. It has no window data. The core sets the paths. |

Background tabs load lazily on restore (REQ-TAB-180). The render actor serves the active tab of the focused window first.

## 15. Print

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
| Query | `SourceMap::forward(tex, line, col)` returns page and boxes | `SourceMap::inverse(page, point)` returns file, line, column |
| Result | Open or activate the tab. Emit `synctex:target`. | Start the editor command from the settings |

The parsed map is cached per `DocId` and `rev`. A live reload drops it (REQ-SYN-120). `SourceMap` takes bytes, so the rule "file access only in `annowltate-watch`" holds.

## 17. Signature extension point

PAdES signing is out of scope for v1. These parts keep it possible without a redesign.

| Part | v1 content | Later PAdES crate |
|---|---|---|
| `SignatureField` in the model | Read signed and unsigned fields. Show signer state as unknown. | Fill `Signed` from the CMS data |
| Port `SignatureProvider` in the domain | Trait only: `fn sign(&self, signed_bytes: &[&[u8]], field: &SignatureField) -> Result<Vec<u8>, DomainError>` returns DER CMS | Implements it with a CMS library and a key store |
| `PdfWriter::save_incremental` | Appends one revision. Never changes earlier bytes. Returns the offset of each written object. | Writes a `/Sig` dictionary with a fixed-size `/Contents` placeholder and a fixed-width `/ByteRange`, patches `/ByteRange`, calls the provider, writes the hex CMS into the placeholder |
| Save check | Earlier signed byte ranges stay a prefix of the output (REQ-SIG-130) | Same check for the new signature |

UNVERIFIED: lopdf `IncrementalDocument` reports object offsets. Fallback: find the unique placeholder by a byte search after the write.

## 18. Logo

The logo files are `assets/logo.svg` and `assets/logo-mark.svg`. Icons for the bundles are generated from `logo-mark.svg` with `tauri icon` in M0.
