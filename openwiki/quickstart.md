---
type: guide
title: Quickstart
description: Task-routing map for annowltate, a Tauri PDF reader and editor. Shows the main commands and which wiki page answers which question.
tags: [quickstart, index, routing, build, test]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-012f2c78e3b1446dfc35803f
    resource: repo://Makefile
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Quickstart

annowltate is a desktop PDF reader and editor. It uses a Rust core (Tauri 2, pdfium, lopdf) and a React frontend. Source code and tests are authoritative. This wiki is an index of evidence.

## Commands

Run `make help` for the list. The main targets:

| Goal | Command |
|---|---|
| Install Node packages | `make install` |
| Fetch the pinned pdfium build | `make pdfium` |
| Start the app with hot reload | `make dev` |
| Build the installer | `make build` |
| Run unit tests | `make test` |
| Run the CI checks | `make ci` |
| Check the layer rules and regenerate diagrams | `make arch` |
| Report requirements without a citation | `make trace` |

Caution: `make ci` runs only the web, Rust lint and Rust test scripts. It does not run `make arch`, `scripts/ci/lint.sh`, the audits or the conformance suite. Run `make arch` after you change dependencies.

## Rules to know

- The domain crate holds ports. Adapter crates implement them. `src-tauri` wires them.
- Only `annowltate-watch` may access files directly. `clippy.toml` enforces this.
- Frontend layers are `ui -> state -> platform -> model`. `ui` must not import `platform`.
- Requirement ids (`REQ-XXX-NN`) live in `docs/requirements/`. Tests cite them.
- Commits use Conventional Commits.

## Where to look

| Question | Page |
|---|---|
<!-- openwiki: broken internal link [/openwiki/architecture/overview.md] link "/openwiki/architecture/overview.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| What are the crates and how do they connect? | [Architecture Overview](/openwiki/architecture/overview.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/domain-ports-and-errors.md] link "/openwiki/architecture/domain-ports-and-errors.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| Which ports and error codes exist? | [Domain Ports and Errors](/openwiki/architecture/domain-ports-and-errors.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/pdf-engine.md] link "/openwiki/architecture/pdf-engine.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How does rendering, text, annotation and form access work? | [PDF Engine](/openwiki/architecture/pdf-engine.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How do commands, events, the tile protocol and path authorization work? | [Tauri Core, IPC and Authorization](/openwiki/architecture/tauri-core-and-ipc.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/watch-and-persistence.md] link "/openwiki/architecture/watch-and-persistence.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How are files read, written, watched and stored as settings? | [File Access, Settings and Watching](/openwiki/architecture/watch-and-persistence.md) |
<!-- openwiki: broken internal link [/openwiki/architecture/frontend.md] link "/openwiki/architecture/frontend.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How is the React app layered? | [Frontend](/openwiki/architecture/frontend.md) |
<!-- openwiki: broken internal link [/openwiki/workflows/document-lifecycle.md] link "/openwiki/workflows/document-lifecycle.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| What happens on open, reload, restore and close? | [Document Lifecycle](/openwiki/workflows/document-lifecycle.md) |
<!-- openwiki: broken internal link [/openwiki/workflows/editing-and-saving.md] link "/openwiki/workflows/editing-and-saving.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How do undo, dirty state, redaction and saving work? | [Editing, Undo and Saving](/openwiki/workflows/editing-and-saving.md) |
<!-- openwiki: broken internal link [/openwiki/workflows/ocr-and-components.md] link "/openwiki/workflows/ocr-and-components.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How is OCR installed and run? | [OCR and Downloadable Components](/openwiki/workflows/ocr-and-components.md) |
<!-- openwiki: broken internal link [/openwiki/workflows/synctex.md] link "/openwiki/workflows/synctex.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How does LaTeX forward and inverse search work? | [SyncTeX](/openwiki/workflows/synctex.md) |
<!-- openwiki: broken internal link [/openwiki/operations/build-ci-release.md] link "/openwiki/operations/build-ci-release.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How do CI, releases, pdfium pinning and updates work? | [Build, CI and Release](/openwiki/operations/build-ci-release.md) |
<!-- openwiki: broken internal link [/openwiki/testing/testing-and-requirements.md] link "/openwiki/testing/testing-and-requirements.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
| How are tests, requirement traceability and conformance organized? | [Testing and Requirements](/openwiki/testing/testing-and-requirements.md) |
