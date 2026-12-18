---
type: crate
title: Domain Ports and Errors
description: The annowltate-domain crate holds shared types, stable error codes, the port traits that adapters implement, and the OCR component install logic written against those ports.
tags: [domain, ports, errors, settings, rust]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-be513246f7069f5cc854df0b
    resource: repo://crates/domain/src/components.rs
  - id: openwiki-source-cd212db23d97c483ccadc03d
    resource: repo://crates/domain/src/lib.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Domain Ports and Errors

<!-- openwiki: broken internal link [/openwiki/architecture/overview.md] link "/openwiki/architecture/overview.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`annowltate-domain` is the innermost Rust crate. It depends only on `serde` and `thiserror`. Adapter crates (`pdf`, `watch`, `ocr`, `synctex`) implement its traits. `src-tauri` wires them together. See [Architecture Overview](/openwiki/architecture/overview.md).

## Identity and errors

- `DocId(u64)` is the only handle the WebView holds for a document. The WebView never sees file paths.
- `DomainError` has one variant per failure the UI must tell apart. `DomainError::code()` maps each variant to a stable `namespace.snake_case` string such as `pdf.password_required` or `component.hash_mismatch`. The frontend and locale files key on these codes. A unit test checks the code format.
- `Result<T>` is an alias over `DomainError`.

## Port traits

| Port | Implemented by | Purpose |
|---|---|---|
<!-- openwiki: broken internal link [/openwiki/architecture/pdf-engine.md] link "/openwiki/architecture/pdf-engine.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `PdfEngine` | `PdfiumEngine` in [PDF Engine](/openwiki/architecture/pdf-engine.md) | Open, render tiles, links, outline, search, text selection, markup, page edits, save, close. |
| `Ocr` | `TesseractCli` | Bitmap and language list in, `OcrWord` list out. |
<!-- openwiki: broken internal link [/openwiki/architecture/watch-and-persistence.md] link "/openwiki/architecture/watch-and-persistence.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `SettingsStore` | `JsonSettings` in [File Access, Settings and Watching](/openwiki/architecture/watch-and-persistence.md) | Load and save `Settings`. |
| `SourceFiles` | `FsSource` | Read a whole file. |
<!-- openwiki: broken internal link [/openwiki/workflows/synctex.md] link "/openwiki/workflows/synctex.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `SourceMap` | `SyncTexParser` in [SyncTeX](/openwiki/workflows/synctex.md) | Forward and inverse SyncTeX queries. |
| `ComponentStore` | `FsComponents` | List, install and remove OCR components. |
| `Downloader` | the app shell | HTTPS fetch with a size cap, cancel check and progress callback. |

`PdfEngine::open` is a default method that calls `open_with_password`. Each open carries a revision number `rev`. Tile URLs include it so a reload never shows stale tiles.

## Settings model

`Settings` is the persisted user state: a recent-file list capped at `RECENT_MAX` (10), the last `Session` with its tabs and groups, `last_session`, `saved_groups`, allowed link domains, signature paths, the SyncTeX editor command, the `SessionStart` mode (`Restore`, `Ask`, `Empty`) and the live-reload settle time. The settle time is clamped between `SETTLE_MIN_MS` (100) and `SETTLE_MAX_MS` (5000) with a default of 300. Older `settings.json` files stay readable: a boolean `restore_session` key is accepted as an alias and mapped to `Restore` or `Empty`. Most fields use `#[serde(default)]` so missing keys do not fail the load.

## OCR component logic

`components.rs` is the one place where domain code already runs a use case on ports. It does not touch files or the network itself.

1. `status` reports each engine and language from a `Manifest`. A component is `available` only if the manifest has a SHA-256 for it.
2. `install` resolves the id to an engine for the current platform or a language, calls `check_url`, requires a SHA-256, downloads through `Downloader` with the manifest size as `max_bytes`, then hands bytes and hash to `ComponentStore::install`. The store verifies the hash.
3. `check_url` accepts only `https` URLs whose host is exactly `github.com`, `objects.githubusercontent.com` or `raw.githubusercontent.com`. User info and ports fail the exact match. The check runs before any download.
4. `remove` resolves the id through the manifest, so unknown ids fail with `ComponentUnavailable`.

<!-- openwiki: broken internal link [/openwiki/workflows/ocr-and-components.md] link "/openwiki/workflows/ocr-and-components.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
Tests use fakes (`FakeStore`, `FakeDownloader`) and check that a refused URL, a missing platform artifact or a download error stops before the store is touched. See [OCR and Downloadable Components](/openwiki/workflows/ocr-and-components.md).

## Documentation drift

`docs/plan/architecture.md` says no use-case module exists in the domain crate. The `components` module already holds install, status and remove use cases.
