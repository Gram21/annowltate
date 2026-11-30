<p align="center">
  <img src="assets/logo.svg" alt="annowltate" width="320">
</p>

annowltate is a free PDF reader and editor. It is open source (GPL-3.0-only). It needs no account and no subscription.

Status: early development (version 0.0.1). The features below work in the code and have unit and integration tests. The user interface has not had a full visual review on all platforms. The CI job `test` runs the Rust tests on macOS, Windows, and Linux. Nobody has tested the release installers on Linux and Windows.

## Features

| Area | What the app does |
|---|---|
| Viewing | Opens PDFs in tabs, reloads a file when it changes on disk, and does not lock the file. Offers view modes, zoom, outline, thumbnails, history navigation, and text search. |
| Annotations | Highlight, underline, strike-out, rectangle, ellipse, ink, note, and free text. The app writes standard PDF annotations that other readers can open. |
| Forms | Fills text fields and check boxes. |
| Signatures | Keeps a list of signature images, removes their background, and recolors them. Shows a preview at the cursor while you place one. The app embeds an applied signature in the page content, so it is hard to remove. It is not a digital signature. |
| Redaction | Removes text, vector paths, annotations, and form fields under a selected page area, and fills image pixels. The result is a full rewrite without earlier revisions. If the app cannot remove content exactly, it replaces that page with an image. |
| Page operations | Rotate, delete, move, insert blank pages, insert pages from another file, merge, extract, and split. |
| OCR | Recognizes text on scanned pages with Tesseract and adds an invisible text layer. English and German data ship with the app. |
| PDF/A | Checks a document for PDF/A-2b blockers. Converts to PDF/A-2b, or to PDF/A-2u when every font has a Unicode mapping. Writes a new file and keeps the source. |
| Metadata | Shows and edits the document information. |
| Printing | Prints through the system dialog. |
| Editing | Undo and redo for all edits, with English and German interface text. |

Planned but not built: SyncTeX links to LaTeX editors, move and resize of placed objects, and a configurable toolbar. The [requirements](docs/requirements/index.md) list the status of each item.

## Documents

| Document | Content |
|---|---|
| [Requirements](docs/requirements/index.md) | What the app must do |
| [Plan](docs/plan/architecture.md) | How the app is built |
| [Assumptions](ASSUMPTIONS.md) | Open decisions and their status |
| [Architecture diagrams](docs/architecture/c4.md) | Generated from code. Do not edit by hand. |

## Build from source

Requirements: Rust (stable), Node.js 24, and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

1. Run `make install` to install the Node packages.
2. Run `make dev` to start the app. This also downloads the pinned pdfium library.
3. Run `make tesseract` to bundle Tesseract for OCR. This needs an installed `tesseract`, plus `dylibbundler` on macOS and `patchelf` on Linux.
4. Run `make test` to run all unit tests.
5. Run `make ci` before you push. Run `make arch` after you change dependencies.
6. Run `make help` to list all targets.

If you skip step 3, OCR uses a `tesseract` found on the `PATH`.

## Bundled components

The app bundles two components. Each one comes from a pinned source.

| Component | Pin | Build command |
|---|---|---|
| pdfium | Release tag and SHA-256 per platform in `pdfium.lock` | `make pdfium` |
| Tesseract program | Linux: `tesseract-ocr=4.1.1-2.1build1` in `.github/workflows/release.yml`. macOS and Windows use the version that Homebrew or Chocolatey installs. | `make tesseract` |
| Tesseract language data | Commit and SHA-256 per file in `tessdata.lock` | `make tesseract` |

`make tesseract` writes the bundle to `vendor/tesseract/current`. The bundle has three folders: `bin/`, `lib/`, and `tessdata/`.

The release build copies `vendor/pdfium/current` and `vendor/tesseract/current` into the app resources.

At run time, the app uses the bundled Tesseract. If no bundle exists, the app uses `tesseract` from the `PATH`.

To use another Tesseract folder, set `ANNOWLTATE_TESSERACT_DIR`. The folder must have the same layout.

To check the language data without a download, run `scripts/tesseract/vendor.sh --verify`.

To add a language, run `shasum -a 256` on its `.traineddata` file and add the hash to `tessdata.lock`.

Warning: `make tesseract` removes the old bundle before it builds a new one.

## OCR

OCR uses Tesseract to recognize text on scanned pages. It adds an invisible text layer to each page.

The default language data is English (`eng`) and German (`deu`). To change the languages at build time, set `TESSERACT_LANGS`, for example `TESSERACT_LANGS="eng fra" make tesseract`.

Each language must have a pin in `tessdata.lock`.

## PDF/A

The app checks and converts documents to PDF/A.

Conversion writes a new file. The source file does not change.

The built-in check lists each item that blocks PDF/A-2b. Some items the converter removes, for example JavaScript and launch actions. Other items block the conversion, for example a font that is not embedded.

PDF/A-2u requires a Unicode mapping for every font. Only the built-in converter produces PDF/A-2u.

If Ghostscript is installed, the app offers it as an external converter for PDF/A-2b. The app checks the Ghostscript result with the built-in check before it offers the file. Ghostscript is not bundled.

Warning: The built-in check does not replace a full validator. Use veraPDF for final validation.

To validate the fixture conversions with veraPDF, complete these steps:

1. Run `scripts/conformance/install-verapdf.sh`. The script installs the pinned veraPDF and prints its path. It needs Java.
2. Run `scripts/verapdf-check.sh`.

Nothing in `make ci` or the CI jobs runs `scripts/verapdf-check.sh`. The `conformance` job runs veraPDF on the saved PDF/A output. See [Pinned veraPDF](docs/plan/testing.md#pinned-verapdf) for the version and how to change it.

## Architecture in short

The Rust core owns the PDF engine (pdfium), the file access, and the file watcher. Tesseract runs as a bundled command-line tool. The WebView shows tiles and handles input. The WebView never sees a file path.
Crates and layers are in [architecture.md](docs/plan/architecture.md). `make arch` checks the crate rules and the frontend layer rules. It fails on any import that the rules do not allow. The `arch` CI job also fails when the committed diagrams differ from the generated ones.

## Licence

GPL-3.0-only. See [LICENSE](LICENSE). The app bundles pdfium and Tesseract (Apache-2.0). The pdfium binaries come from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) and are checked against `pdfium.lock`.
