<p align="center">
  <img src="assets/logo.svg" alt="annowltate" width="320">
</p>

annowltate is a free PDF reader and editor. It is open source (GPL-3.0-only). It needs no account and no subscription.

Status: early development (version 0.0.1). The features below work in the code and have unit and integration tests. The user interface has not had a full visual review on all platforms. Linux and Windows builds exist only in the release workflow and are untested.

## Features

| Area | What the app does |
|---|---|
| Viewing | Opens PDFs in tabs, reloads a file when it changes on disk, and does not lock the file. Offers view modes, zoom, outline, thumbnails, history navigation, and text search. |
| Annotations | Highlight, underline, strike-out, rectangle, ellipse, ink, note, and free text. The app writes standard PDF annotations that other readers can open. |
| Forms | Fills text fields and check boxes. |
| Signatures | Keeps a list of signature images, removes their background, and recolors them. Shows a preview at the cursor while you place one. The app embeds an applied signature in the page content, so it is hard to remove. It is not a digital signature. |
| Redaction | Burns selected page areas into the page. The page becomes an image, so the covered text is gone. |
| Page operations | Rotate, delete, move, insert blank pages, insert pages from another file, merge, extract, and split. |
| OCR | Recognizes text on scanned pages with Tesseract and adds an invisible text layer. English and German data ship with the app. |
| Metadata | Shows and edits the document information. |
| Printing | Prints through the system dialog. |
| Editing | Undo and redo for all edits, with English and German interface text. |

Planned but not built: PDF/A conversion, SyncTeX links to LaTeX editors, move and resize of placed objects, and a configurable toolbar. The [requirements](docs/requirements/index.md) list the status of each item.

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
3. Run `make tesseract` to bundle Tesseract for OCR. This needs an installed `tesseract`, plus `dylibbundler` on macOS and `patchelf` on Linux.
4. Run `make test` to run all unit tests.
5. Run `make ci` before you push. Run `make arch` after you change dependencies.
6. Run `make help` to list all targets.

If you skip step 3, OCR uses a `tesseract` found on the `PATH`.

## Architecture in short

The Rust core owns the PDF engine (pdfium), the file access, and the file watcher. Tesseract runs as a bundled command-line tool. The WebView shows tiles and handles input. The WebView never sees a file path.
Crates and layers are in [architecture.md](docs/plan/architecture.md). CI checks the dependency rules.

## Licence

GPL-3.0-only. See [LICENSE](LICENSE). The app bundles pdfium and Tesseract (Apache-2.0). The pdfium binaries come from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) and are checked against `pdfium.lock`.
