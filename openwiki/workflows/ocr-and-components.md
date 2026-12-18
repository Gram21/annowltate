---
type: workflow
title: OCR and Downloadable Components
description: How the Tesseract engine and language data are downloaded on demand with host allow-listing and hash checks, unpacked safely, and then used to add an invisible text layer to scanned pages.
tags: [workflow, ocr, tesseract, components, download, security]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-be513246f7069f5cc854df0b
    resource: repo://crates/domain/src/components.rs
  - id: openwiki-source-60116a8600fc8d1006466e31
    resource: repo://crates/ocr/src/lib.rs
  - id: openwiki-source-af6ffd8623452587efd512e1
    resource: repo://crates/watch/src/components.rs
  - id: openwiki-source-eb9df9b4d61f604c7616b9bb
    resource: repo://src-tauri/ocr-components.json
  - id: openwiki-source-99b0214e9f2113a0f6a2cf92
    resource: repo://src-tauri/src/main.rs
  - id: openwiki-source-6955f0be3ca2931a03cf11e8
    resource: repo://src-tauri/src/ocr_components.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# OCR and Downloadable Components

<!-- openwiki: broken internal link [/openwiki/architecture/domain-ports-and-errors.md] link "/openwiki/architecture/domain-ports-and-errors.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/architecture/watch-and-persistence.md] link "/openwiki/architecture/watch-and-persistence.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
Tesseract is not bundled with the app. The user installs the engine and language files on demand. See [Domain Ports and Errors](/openwiki/architecture/domain-ports-and-errors.md) for the ports and [File Access, Settings and Watching](/openwiki/architecture/watch-and-persistence.md) for the store.

## Split of responsibilities

| Part | Location | Role |
|---|---|---|
| Install rules and ports | `crates/domain/src/components.rs` | `Manifest`, `ComponentStore`, `Downloader`, `check_url`, `install`, `remove`, `status` |
| Store adapter | `crates/watch/src/components.rs` | `FsComponents`: hash check, safe unpack, atomic file writes |
| Downloader and IPC | `src-tauri/src/ocr_components.rs` | HTTPS client, progress events, `components_*` commands |
| Pinned manifest | `src-tauri/ocr-components.json` | Embedded at build time with `include_str!` |
| Recognition | `crates/ocr/src/lib.rs` | `TesseractCli`, page loop, language checks |
| Text layer | `crates/pdf/src/ocr.rs` | `add_text_layer` writes the words |

## Install flow

1. `components_install` clears the cancel flag and runs on a blocking thread. It handles each id in order.
2. `components::install` resolves the id. The id `tesseract` selects the engine entry for the platform key (for example `macos-aarch64`). Other ids select a language.
3. `check_url` accepts only `https` URLs on `github.com`, `objects.githubusercontent.com` and `raw.githubusercontent.com`. The host must match exactly.
4. A component without a `sha256` in the manifest is unavailable. The checked-in manifest has no engine artifact yet (empty URL, `sha256: null`). Release builds pin the engine archives. Languages from `tessdata_fast` are pinned to a commit with a SHA-256.
5. The downloader follows at most five redirects and each hop must pass `check_url`. It stops when the body exceeds the manifest size, when the user cancels, and after a 900 second timeout. It emits `ocr:component_progress`.
6. `FsComponents::install` compares the SHA-256 of the bytes with the pinned value before any write. A mismatch returns `ComponentHashMismatch` and writes nothing.
7. A language file is written with `atomic_write` to `tessdata/<id>.traineddata`. Ids must be plain names.
8. An engine archive is unpacked into a staging folder next to `engine/`. The check for `bin/tesseract` runs there. Only then the old `engine/` is replaced by a rename. A failed unpack removes the staging folder.

## Safe unpack

The archive is a gzip tar. The unpacker refuses the archive when:

- an entry is a link or a special file;
- a path has a parent, root or prefix component, or `unpack_in` rejects it;
- the extracted size passes `MAX_EXTRACTED` (256 MiB);
- `bin/tesseract` is missing.

The root folder is `ANNOWLTATE_OCR_DIR` if set, otherwise `<app data>/ocr`.

## Recognition flow

`doc_ocr` takes pages, language codes and a `force` flag.

1. `check_languages` fails with the missing code if a language is not installed.
2. `recognize_pages` loops over the pages. It stops after the current page on cancel (`ocr_cancel`). It skips pages that already have text unless `force` is set, and emits `ocr:progress`.
3. For each page the engine renders a bitmap at `OCR_SCALE`. `TesseractCli` validates language codes as alphanumeric or underscore, sends a PNG on stdin, reads TSV on stdout and sets `TESSDATA_PREFIX`. No file is written.
4. `parse_tsv` keeps word rows only.
<!-- openwiki: broken internal link [/openwiki/workflows/editing-and-saving.md] link "/openwiki/workflows/editing-and-saving.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
5. All layers go through one `edit_bytes` call, so OCR is a single undo step. See [Editing, Undo and Saving](/openwiki/workflows/editing-and-saving.md). `add_text_layer` adds the words as invisible text (render mode 3).

## Tests

Unit tests next to each module cite `REQ-OCR-*`. They cover the redirect and size limits, the allow-listed manifest, hash mismatch, parent-path and symlink archives, expansion past the limit, and cancel during recognition.
