---
type: architecture
title: Architecture Overview
description: Ports-and-adapters layout of annowltate, the Rust workspace crates, the frontend layers, and the checks that enforce each dependency rule.
tags: [architecture, layering, ports-and-adapters, tauri, rust, react]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-836f76096d3bc5c59640926f
    resource: repo://architecture/model.yaml
  - id: openwiki-source-651d1fb6c9e49916a916ab51
    resource: repo://Cargo.toml
  - id: openwiki-source-e28533de6827635caf8da428
    resource: repo://clippy.toml
  - id: openwiki-source-668a05f8501ade278052354f
    resource: repo://crates/watch/src/lib.rs
  - id: openwiki-source-012f2c78e3b1446dfc35803f
    resource: repo://Makefile
  - id: openwiki-source-95025fc920c59c3e571ecd7e
    resource: repo://scripts/ci/arch.sh
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Architecture Overview

annowltate is a Tauri 2 desktop PDF reader and editor. A Rust core does all PDF work and file access. A React WebView draws the UI. The two sides talk over Tauri IPC and a custom `owl://` protocol for page tiles.

## Rust workspace

The workspace members are `crates/domain`, `crates/pdf`, `crates/watch`, `crates/ocr`, `crates/synctex` and `src-tauri` (root `Cargo.toml`).

| Crate | Role | Page |
|---|---|---|
<!-- openwiki: broken internal link [/openwiki/architecture/domain-ports-and-errors.md] link "/openwiki/architecture/domain-ports-and-errors.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `annowltate-domain` | Types, error codes and port traits. No adapter dependencies. | [Domain Ports and Errors](/openwiki/architecture/domain-ports-and-errors.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/pdf-engine.md] link "/openwiki/architecture/pdf-engine.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `annowltate-pdf` | `PdfEngine` on pdfium and lopdf. | [PDF Engine](/openwiki/architecture/pdf-engine.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/watch-and-persistence.md] link "/openwiki/architecture/watch-and-persistence.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `annowltate-watch` | Settings, source files, file watching, component store. The only crate that opens files. | [File Access, Settings and Watching](/openwiki/architecture/watch-and-persistence.md) |
<!-- openwiki: broken internal link [/openwiki/workflows/ocr-and-components.md] link "/openwiki/workflows/ocr-and-components.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `annowltate-ocr` | `Ocr` through the Tesseract command line. | [OCR and Downloadable Components](/openwiki/workflows/ocr-and-components.md) |
<!-- openwiki: broken internal link [/openwiki/workflows/synctex.md] link "/openwiki/workflows/synctex.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `annowltate-synctex` | `SourceMap` with an own SyncTeX parser. | [SyncTeX](/openwiki/workflows/synctex.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| `annowltate` (`src-tauri`) | Composition root: IPC handlers, protocol, menu, windows, authorization. | [Tauri Core, IPC and Authorization](/openwiki/architecture/tauri-core-and-ipc.md) |

Adapters depend on the domain. The domain does not depend on adapters. `annowltate-ocr` may also use `annowltate-watch` for component paths. `src-tauri` may use every crate. Use cases are not yet a separate layer: IPC handlers in `src-tauri/src/main.rs` call the adapters directly, and only the OCR component logic in the domain crate is written against ports with test fakes.

## Frontend

<!-- openwiki: broken internal link [/openwiki/architecture/frontend.md] link "/openwiki/architecture/frontend.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
The WebView code in `src/` has four layers: `ui`, `state`, `platform`, `model`. `ui` may use `state` and `model`. `state` may use `platform` and `model`. `platform` may use `model`. `ui` must not import `platform`, and only `platform` may import `@tauri-apps/*`. See [Frontend Layers and State](/openwiki/architecture/frontend.md).

## How the rules are enforced

| Rule | Check |
|---|---|
| Allowed edges between crates and between frontend layers | `architecture/model.yaml` lists the allowed pairs. `scripts/arch/c4.mjs` derives real edges from crate manifests and imports and fails on any other edge. |
| Domain purity | `c4.mjs` fails if `annowltate-domain` depends on anything except `serde` and `thiserror`. |
| Every crate and `src/` folder is modeled | `c4.mjs` reports missing components and ghost components. |
| Tauri imports only in `platform` | `c4.mjs` reports `@tauri-apps` imports elsewhere. |
| Diagrams are current | `scripts/ci/arch.sh` regenerates `docs/architecture/c4.md` and fails on a git diff. `make arch` regenerates without the diff check. |
| Direct file access only in `annowltate-watch` | `clippy.toml` lists `std::fs` functions and `Path::exists`, `is_file`, `is_dir` as `disallowed-methods`. CI runs clippy with `-D warnings`. |

The clippy rule is opt-out per item. `annowltate-watch` marks its file-access functions with `#[allow(clippy::disallowed_methods)]`. Other crates use the same attribute mostly in tests and fixtures. The lint covers listed `std::fs` calls only, so it does not stop other ways to reach the disk.

## Cross-cutting design points

- The WebView identifies a document by `DocId` and never sends a path for reading or writing. The core authorizes paths from dialogs, the command line, the OS open event and the saved settings.
- Page pixels come from the Rust side as tiles, so one PDF engine decides geometry for text, forms and annotations.
- Edits change the in-memory pdfium document or lopdf bytes and are written back by an explicit save.
- Errors cross the boundary as the stable codes from `DomainError::code`. The UI turns them into localized text.

## Documentation drift

- `docs/plan/architecture.md` says the domain crate has no use-case module. `components.rs` already holds install, status and remove logic.
- The IPC table in the same document omits `window_new` and `tab_move`, which `src-tauri/src/main.rs` defines. It lists `window_open` and `tab_transfer` as planned instead.
- `make ci` does not run the architecture check. Run `make arch` after dependency changes.
