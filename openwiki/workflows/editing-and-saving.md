---
type: workflow
title: Editing, Undo and Saving
description: How annotation, markup, form, page and redaction edits become byte snapshots with undo and redo, how the dirty flag works, and how saving writes the file.
tags: [workflow, editing, undo, redo, save, dirty, redaction, signatures]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-2f68e3f1964e906a965cf098
    resource: repo://crates/pdf/src/meta.rs
  - id: openwiki-source-f8dce33a1f557133d7ae28f4
    resource: repo://crates/pdf/src/redact.rs
  - id: openwiki-source-46c3825e60efa32ff5fae2cf
    resource: repo://src-tauri/src/edits.rs
  - id: openwiki-source-99b0214e9f2113a0f6a2cf92
    resource: repo://src-tauri/src/main.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Editing, Undo and Saving

<!-- openwiki: broken internal link [/openwiki/workflows/document-lifecycle.md] link "/openwiki/workflows/document-lifecycle.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/architecture/pdf-engine.md] link "/openwiki/architecture/pdf-engine.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
Edits are whole-document byte snapshots. The Rust core owns them. The WebView sends commands and receives events. See [Document Lifecycle](/openwiki/workflows/document-lifecycle.md) for open and reload, and [PDF Engine](/openwiki/architecture/pdf-engine.md) for the engine.

## Edit path

Every mutating command follows one shape in `src-tauri/src/main.rs`:

1. Take `before` from `engine.save(id)`.
2. Apply the change in the engine, or compute new bytes from `before`.
3. Call `commit(app, id, before, bytes)`.

`commit` pushes `before` onto the document's `Edits` undo stack, calls `reload` and emits `doc:dirty`. The reload bumps the revision, so cached tiles become stale. Helpers `edit_bytes` (pure byte transforms) and `markup_rects` (text markup) use the same path. `doc_markup` first snaps the dragged region to text rectangles and does nothing if none are found.

## Undo, redo and dirty

`src-tauri/src/edits.rs` holds `Edits`:

- `UNDO_MAX` is 10. The oldest snapshot is dropped past that limit.
- A new edit clears the redo stack.
- `saved_at` marks the undo depth that matches the file on disk. `dirty()` is true when the depth differs, so undo back to the saved depth is clean again.
- If undo passes the saved state and a new edit follows, `saved_at` becomes `None`. The document stays dirty.
- Trimming the oldest snapshot shifts `saved_at` down by one.

`doc_undo` and `doc_redo` call `step`. It saves the current bytes, swaps them with the popped snapshot, reloads and emits `doc:dirty`. A disk reload that is not an own write clears the edits (see the watcher callback in the lifecycle page).

## Redaction

`doc_redact` takes pages with rectangles, a fill colour, a `sanitize` flag and a `confirmed` flag.

- If the file has a digital signature and `confirmed` is false, it returns the error code `signature.rewrite`. The UI asks the user to confirm.
- For each page, `remove_under_marks` in `crates/pdf/src/redact.rs` removes glyphs, paths, images and annotations under the marks. It returns `None` when content cannot be removed exactly.
- In that case `redact_page` renders the page at scale 2, paints boxes with `burn` and replaces the page with an image through `flatten_page`. The page then loses text, links and annotations. The report lists these `raster_pages`.
- With `sanitize`, `sanitize` removes JavaScript, embedded files, XMP, document info and attachments.
- The result is one `commit`, so a whole redaction is one undo step.

## Saving

`save_doc` builds bytes with `saved_bytes`:

1. `engine.save` returns the edited document.
2. `touch_mod_date` updates the modification date.
3. `append_update` compares with the bytes on disk. For a signed file it writes only changed objects as an incremental update, so the signed byte range stays a prefix. For an unsigned file it returns the edited bytes.

`write_file` checks authorization, records a fingerprint of the bytes in `own_writes`, then calls `annowltate_watch::atomic_write`. The watcher ignores a change whose fingerprint matches, so a save does not reload the document. Then `mark_saved` and `doc:dirty` follow. `doc_save_as` picks a path with a dialog and offers a name suffix.

## Signatures and PDF/A

- Stored signature images are PNGs in settings. `sig_add` accepts only data that starts with the PNG magic bytes and stays under `SIGNATURE_MAX_B64`. Background removal, recolour and crop live in `src/model/signature.ts`.
- `doc_pdfa_check` reports PDF/A blockers. The conversion uses Ghostscript through `annowltate_watch::ghostscript_pdfa` and checks the result again.

## Frontend side

`src/model/markup.ts` defines tools (markup, shapes, select, redact and others) and style defaults. `src/model/history.ts` is page navigation history, not edit history. Undo and redo for content live only in the core.
