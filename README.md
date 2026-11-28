<p align="center">
  <img src="assets/logo.svg" alt="annowltate" width="320">
</p>

annowltate is a free PDF reader and editor. It is open source (GPL-3.0-only). It needs no account and no subscription.

Status: walking skeleton (M0). The app opens PDFs in tabs and reloads them when the file changes. Annotation, forms, page operations, and printing are planned. See the [roadmap](docs/plan/roadmap.md).

## Goals

- View PDFs fast, with live reload and no file lock.
- Write standard PDF annotations that other tools can read (ISO 32000).
- Edit pages, forms, and metadata without paid tools.
- Run on macOS, Linux, and Windows.

## Documents

| Document | Content |
|---|---|
| [Requirements](docs/requirements/index.md) | What the app must do |
| [Plan](docs/plan/architecture.md) | How the app is built |
| [Assumptions](ASSUMPTIONS.md) | Open decisions and their status |
| [C4 diagrams](docs/architecture/c4.md) | Generated from code. Do not edit by hand. |

## Build from source

Requirements: Rust (stable), Node.js 24, and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

1. Run `make install` to install the Node packages.
2. Run `make dev` to start the app. This also downloads the pinned pdfium library.
3. Run `make test` to run all unit tests.
4. Run `make help` to list all targets.

## Architecture in short

The Rust core owns the PDF engine (pdfium), the file access, and the file watcher. The WebView shows tiles and handles input. The WebView never sees a file path.
Crates and layers are in [architecture.md](docs/plan/architecture.md). CI checks the dependency rules.

## Licence

GPL-3.0-only. See [LICENSE](LICENSE). The pdfium binaries come from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) and are checked against `pdfium.lock`.
