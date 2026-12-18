---
type: crate
title: File Access, Settings and Watching
description: annowltate-watch is the only crate that touches the file system. It reads sources, writes atomically, stores settings, watches files for changes, installs OCR components safely and runs Ghostscript.
tags: [watch, filesystem, settings, atomic-write, file-watch, components, ghostscript]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-e28533de6827635caf8da428
    resource: repo://clippy.toml
  - id: openwiki-source-af6ffd8623452587efd512e1
    resource: repo://crates/watch/src/components.rs
  - id: openwiki-source-05b40e881b50b2989b79c586
    resource: repo://crates/watch/src/ghostscript.rs
  - id: openwiki-source-668a05f8501ade278052354f
    resource: repo://crates/watch/src/lib.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# File Access, Settings and Watching

<!-- openwiki: broken internal link [/openwiki/architecture/domain-ports-and-errors.md] link "/openwiki/architecture/domain-ports-and-errors.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`annowltate-watch` implements the file-facing ports from [Domain Ports and Errors](/openwiki/architecture/domain-ports-and-errors.md). The crate comment says it is the only crate that touches `std::fs`, and that no handle stays open: files are read fully, then closed (REQ-LIV-10).

## The file access rule

`clippy.toml` lists `std::fs` read, write, copy, rename, remove, directory, metadata, `File` and `OpenOptions` calls, and `Path::exists`, `is_file` and `is_dir`, as `disallowed-methods`. Inside `annowltate-watch`, each function that needs one carries `#[allow(clippy::disallowed_methods)]`. Other crates use the same attribute mostly in tests. This makes every file operation in the product code visible in one crate. The `src-tauri` crate calls helpers such as `existing_file`, `path_exists`, `atomic_write` and `looks_like_pdf` and never opens files itself.

## Reading and writing

| Item | Behavior |
|---|---|
| `FsSource` | `SourceFiles` adapter. Reads a whole file. |
| `existing_file`, `path_exists`, `file_names`, `remove_file`, `synctex_file` | Small wrappers that other crates use. |
| `looks_like_pdf` | Requires `%PDF-` at the start and `%%EOF` in the last 1024 bytes. Used to reject half-written files. |
| `atomic_write` (REQ-PLT-90) | Writes a temp file `.<name>.owl-<pid>.tmp` in the target folder, copies the target permissions, calls `fsync`, renames over the target, and syncs the folder on Unix. On Windows the rename retries for 2 seconds because another process can hold the file. A failed rename removes the temp file. |

## Settings

`JsonSettings` implements `SettingsStore`. `load` returns defaults when the file is missing or invalid, so a damaged settings file never blocks start. `save` creates the folder, sets mode `0600` on Unix and writes through `atomic_write`.

## File watching

`FileWatch::start` watches one file and calls `on_change` with the new bytes. It works as follows:

1. It hashes the initial bytes with blake3.
2. A debounced native watcher (`notify`) watches the parent folder. Events for the file name call a shared `check`.
3. `check` reads the file, accepts it only if `looks_like_pdf`, and calls `on_change` only if the hash differs from the last seen hash. It retries up to 10 times at 200 ms intervals for writers that finish late.
4. If the native watcher cannot start, a thread polls every second (REQ-LIV-130).

<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/workflows/document-lifecycle.md] link "/openwiki/workflows/document-lifecycle.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`set_live(false)` pauses reloading. `set_live(true)` runs `check`, so a change made during the pause is picked up (REQ-LIV-110). `mark_own_write` stores the hash of bytes the app saved, so its own save does not trigger a reload (REQ-LIV-120). Dropping the `FileWatch` stops the poll thread. The core wires this in [Tauri Core, IPC and Authorization](/openwiki/architecture/tauri-core-and-ipc.md) and the reload flow is in [Document Lifecycle](/openwiki/workflows/document-lifecycle.md).

## OCR component store

<!-- openwiki: broken internal link [/openwiki/workflows/ocr-and-components.md] link "/openwiki/workflows/ocr-and-components.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`FsComponents` implements `ComponentStore` under one root with `engine/` (the Tesseract tree) and `tessdata/` (`<id>.traineddata`). It is the trust boundary for downloaded data (see [OCR and Components](/openwiki/workflows/ocr-and-components.md)).

- `install` rejects ids that are not ASCII letters, digits or `_`, which stops path traversal. It also rejects bytes whose SHA-256 differs from the expected hash with `ComponentHashMismatch`.
- A language file is written with `atomic_write`.
- The engine is a gzip tar. It unpacks into a staging folder `.engine-<pid>-<nanos>.tmp`. Extraction rejects links, special entries and any path component other than normal names, and caps the extracted size at 256 MiB (`ComponentTooLarge`). The archive must contain `bin/tesseract` (or `tesseract.exe`). Only then does the old `engine/` get replaced by a rename. A failed install removes the staging folder and leaves no partial tree.

## Ghostscript

`ghostscript()` finds `gs` on `PATH` or in the Homebrew folders, which macOS apps do not get on `PATH`. `ghostscript_pdfa` writes the PDF and the sRGB profile to a temporary folder, runs `gs` with `-dPDFA=2` and an output intent definition, reads the result and removes the folder. Ghostscript is AGPL, so the code runs it only as an external process and never links it. The PDF/A flow in the core uses it as an optional converter.
