---
type: crate
title: PDF Engine (annowltate-pdf)
description: How annowltate-pdf runs pdfium on one actor thread for rendering and text, and edits file bytes with lopdf for annotations, forms, pages, metadata, redaction, OCR text and PDF/A.
tags: [pdf, pdfium, lopdf, rendering, actor, redaction, pdfa]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-f129e707d178407b58fb0705
    resource: repo://crates/pdf/src/annots.rs
  - id: openwiki-source-571999ecce319734d2a0d5e4
    resource: repo://crates/pdf/src/lib.rs
  - id: openwiki-source-2f68e3f1964e906a965cf098
    resource: repo://crates/pdf/src/meta.rs
  - id: openwiki-source-2ff68df68d9ec17520790a99
    resource: repo://crates/pdf/src/pages.rs
  - id: openwiki-source-f8dce33a1f557133d7ae28f4
    resource: repo://crates/pdf/src/redact.rs
  - id: openwiki-source-46877b83ae627069c6a72b9c
    resource: repo://crates/pdf/src/robust.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# PDF Engine (annowltate-pdf)

<!-- openwiki: broken internal link [/openwiki/architecture/domain-ports-and-errors.md] link "/openwiki/architecture/domain-ports-and-errors.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`annowltate-pdf` implements the `PdfEngine` port from [Domain Ports and Errors](/openwiki/architecture/domain-ports-and-errors.md). It has two halves with different data models.

| Half | Works on | Used for |
|---|---|---|
| `PdfiumEngine` in `lib.rs` | pdfium document handles owned by one thread | Open, render tiles, links, outline, search, text selection, shape markup, page rotation, save. |
| Byte-level modules (`annots`, `forms`, `pages`, `meta`, `props`, `redact`, `pdfa`, `ocr`) | A PDF as `&[u8]` parsed by lopdf | Annotation and form edits, page rebuilds, metadata and XMP, redaction, PDF/A, OCR text layer. Each function returns new bytes. |

## The pdfium actor

pdfium is not thread-safe, so `PdfiumEngine::new` binds the shared library and starts a thread named `pdfium-actor`. That thread owns the `Pdfium` instance and every loaded `PdfDocument`. Callers hold a `Sender<Msg>` behind a mutex. Each trait method builds a `Msg` with a reply channel through `call` and blocks for the answer. If the actor is gone, `call` returns `PdfInvalid("actor stopped")`. `close` is fire-and-forget.

Before it handles any message that names a document, the actor marks the document as most recently used and calls `ensure`, which reloads an evicted handle from stored bytes.

### Handle eviction

`Sources` keeps the source bytes and password of each open document, a least-recently-used list and a set of dirty ids. After each message, `evict` closes the pdfium handle of clean documents beyond the most recent `OPEN_HANDLES` (8). The bytes stay, so the next request rebuilds the handle. A document whose pdfium handle holds edits that exist nowhere else (page rotation, shape markup) is marked dirty and never evicted. This lets many tabs stay open without many live pdfium documents (REQ-TAB-190).

### Opening

`load` passes the bytes through `forms::display_appearances` first, so form fields that need generated appearances display correctly. A pdfium password error becomes `PasswordRequired`. Any other load error becomes `PdfInvalid`. `open` returns `DocInfo` with page sizes, page labels, a title (metadata title or file name) and an XFA flag. A failed open leaves other documents untouched. A reopen that fails keeps the previous good version.

### Rendering and text

`render` can produce a whole page or one tile at a given scale, with or without annotations. Output is a `Bitmap` that the core sends to the WebView as raw RGBA. Text functions use pdfium text pages. `select.rs` maps points to character indexes and returns spans and word or line bounds. `snap_text` and `text_in` return line rectangles and text for a region.

## Byte-level editing

Each edit function parses with lopdf, changes objects and writes bytes. Edits write standard PDF objects, so other viewers show them.

- **Annotations** (`annots.rs`): add shapes, ink, notes, free text, images and stamps with appearance streams, list annotations, delete by index or point, set contents, reply, move, resize and restyle. Geometry follows the displayed page, including rotation and crop box.
- **Forms** (`forms.rs`): list fields per page, set text, checkbox, radio and choice values with generated appearances, reset, flatten. `settle` clears `NeedAppearances` on save.
- **Pages** (`pages.rs`): `rebuild` with a new page order underlies delete, move and extract. `split`, `insert` and `merge` build new files.
- **Metadata** (`meta.rs`, `props.rs`): read and write Info fields and XMP, detect a digital signature, and read document properties.
- **Redaction** (`redact.rs`): `remove_under_marks` removes glyphs, paths, images and annotations under the marks on a page and returns `None` when it cannot remove content exactly. The caller then renders the page, paints the marks with `burn`, and replaces the page with the image through `flatten_page`. That page loses its text layer, links and annotations. `sanitize` removes extra data.
- **OCR** (`ocr.rs`): `add_text_layer` adds an invisible text layer from recognized words.
- **PDF/A** (`pdfa.rs`): `check` lists blockers, `convert` fixes what it can and reports the rest.

### Signed and encrypted files

`meta::append_update` writes edits to a signed document as an incremental update that contains only changed objects. The original byte range stays a prefix of the output, so an existing signature stays verifiable. Tests check this for save, page deletion and pdfium saves. lopdf edits refuse encrypted files. Saving an unlocked encrypted document keeps it encrypted.

## Robustness

`robust.rs` (REQ-NFR-80) mutates six fixtures by truncation and random byte changes with a fixed seed. It runs the byte-level functions under `catch_unwind` and requires an error and never a panic. Other tests cover rotated and cropped pages, signed byte ranges, `NeedAppearances` handling, and render comparison before and after save.

## Related

<!-- openwiki: broken internal link [/openwiki/workflows/editing-and-saving.md] link "/openwiki/workflows/editing-and-saving.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
How the core calls these functions, snapshots bytes for undo and reopens the engine with new bytes: [Editing, Undo and Saving](/openwiki/workflows/editing-and-saving.md) and [Tauri Core, IPC and Authorization](/openwiki/architecture/tauri-core-and-ipc.md).
