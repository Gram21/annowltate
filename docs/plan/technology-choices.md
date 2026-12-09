# Technology Choices

Library choice per hard feature. Versions and licenses were checked on 2026-11-28 against crates.io, npm, and upstream repositories.
`UNVERIFIED` marks every claim that was not checked against a primary source.
Fixed decisions (Tauri 2, React 19, pdfium-render, lopdf) are not compared again.

## Risk list

Hardest first. Each risk has a spike or check in [roadmap.md](roadmap.md).

| # | Risk | Why hard | Mitigation | Milestone |
|---|---|---|---|---|
| 1 | PDF/A conversion | No GPL-compatible Rust converter exists. Unembedded fonts, transparency, and color spaces need deep rewrites. | Convert only candidates that pass a pre-check. Validate with the pinned veraPDF by hand with `scripts/verapdf-check.sh`. The `conformance` job runs veraPDF on `pdfa-*.pdf`. Offer external Ghostscript as an option. Report clear reasons for refusal. | M7 |
| 2 | Redaction correctness | pdfium-render does not expose `remove_object`. Text under a mark can stay in content streams, fonts, or earlier revisions. | Own lopdf content stream walker removes glyphs, paths, and annotations under a mark and fills image pixels under a mark. Then a full rewrite with lopdf. If the walker cannot remove content exactly, rasterize the page with pdfium and flatten it. Test by text extraction and raw byte search. | M6 |
| 3 | OCR bundling | The app runs the Tesseract CLI (`TesseractCli`), not a Rust binding. `scripts/tesseract/vendor.sh` packs the installed engine per platform. Cross builds on macOS x64 and Linux arm64 are untested. | Spike in M0 on all 5 runners. Fallback: `leptess` with vendored static libraries. | M0, M6 |
| 4 | pdfium binary supply | The code enables feature `pdfium_8125` (`crates/pdf/Cargo.toml`). `pdfium.lock` pins `chromium/8179`. The feature and the binary do not match yet. | Pin an explicit `pdfium_NNNN` feature that matches the binary. Pin SHA-256 values in `pdfium.lock` (done). Run `gh attestation verify` (planned: `scripts/pdfium/fetch.sh` checks SHA-256 only). | M0 |
| 5 | Live reload on Windows | A directory watch may block a rename-replace by LaTeX tools. | Integration test with the `latex/` rebuild script on `windows-latest` in M1. The `latex/` script does not exist yet. Fallback: polling only. | M1 |
| 6 | Annotation overlay | Hiding editable annotations in pdfium needs a flag API. | M1 spike. Fallback: set `/F` with lopdf before pdfium loads the bytes. | M1 |
| 7 | macOS E2E | `tauri-driver` supports only Linux and Windows. | Probe smoke run on macOS like SaiLoR. Full E2E on Linux and Windows. | M0 |
| 8 | Native print | Tauri 2 has no print API with page range control. Each OS needs its own FFI code, and CI cannot test a physical printer. | One module per OS in `annowltate-print`. Unit tests for the print file. Manual print checklist per OS before release. Fallback: wry `WebView::print()`. Status: not started. `app_print` uses the WebView path. | M2 spike, M3 |
| 9 | SyncTeX parser | The pure-Rust crates are weeks old. The C reference parser needs `cc`, zlib, and a file path. | Spike on the `synctex/` fixture in M2. Port `SourceMap` takes bytes, so the parser can change. Status: the code uses its own parser (`SyncTexParser`). No third-party SyncTeX crate is a dependency. | M2 |
| 10 | Foreign annotation fixtures | Acrobat and Foxit fixtures need licensed apps and a manual export. Their redistribution terms are unclear. | Create the files by hand once, commit them with a source note, and check their terms. Generated fixtures cover the rest. | M3 |

## Hard features

| Feature | Choice | License | Maturity | Size impact | Rejected and why |
|---|---|---|---|---|---|
| Render, text, search, forms | `pdfium-render` 0.9.6 plus bblanchon `pdfium-binaries` `chromium/8179` | MIT OR Apache-2.0. PDFium BSD-3-Clause. Binary repo MIT. | Mature. Chromium engine. | about 6 MB per platform (UNVERIFIED) | `hayro` 0.9 (still in development, no forms). `pdf.js` (second engine, see [architecture.md](architecture.md#3-rendering)). |
| Structure edits, incremental save | `lopdf` 0.46.0 | MIT | Mature. `IncrementalDocument` exists. | small | pdfium save (no incremental save in pdfium-render, TODO in `document.rs`) |
| Form filling | pdfium form API through `pdfium-render` | as above | Wrapper coverage UNVERIFIED | none | If the wrapper lacks setters: lopdf writes `/V` and a generated appearance stream |
| File watch | `notify` 9.0.0 plus `notify-debouncer-full` 0.8.0 | CC0-1.0, MIT OR Apache-2.0 | Mature | small | Own polling only (slower, kept as fallback) |
| Hash | `blake3` 1.8.8 (file change detection). `sha2` 0.10.9 (OCR component SHA-256 check). | CC0-1.0 OR Apache-2.0. `sha2` MIT OR Apache-2.0 | Mature | small | The component manifest uses SHA-256, so `sha2` is used there. `blake3` is used for file change detection. |
| Atomic write | `std::fs::rename` plus `sync_all`, with a temp file in the target folder. No `tempfile` in production code. | MIT OR Apache-2.0 | Mature | small | `atomic-write-file` 0.3.1 (BSD-3-Clause, adds little over 20 lines) |
| OCR | Tesseract CLI run as a process (`TesseractCli`). The engine archive version comes from the `.version` file that `scripts/tesseract/vendor.sh` writes. Linux release builds install apt `tesseract-ocr` 4.1.1-2.1build1. Download `tessdata_fast` on demand: `eng` (4.1 MB), `deu` (1.5 MB), and 13 more languages. | Tesseract Apache-2.0. Data Apache-2.0. Leptonica BSD-style (SPDX UNVERIFIED). | Engine mature. macOS and Windows use the versions that brew and choco install. | about 15 MB (UNVERIFIED) | `ocrs` 0.14 (Latin model only, umlaut quality UNVERIFIED, model CC-BY-SA-4.0 with GPL compatibility UNVERIFIED). `leptess` 0.14 (stale since 2023, kept as fallback). |
| Signature background removal (planned, not a dependency yet) | `imageproc` 0.27.0 (`otsu_level`, `adaptive_threshold`) plus `image` 0.25.10 | MIT, MIT OR Apache-2.0 | Mature | small | ML segmentation (model size, licenses, not needed for ink on paper) |
| Metadata (Info, XMP) | lopdf for Info. XMP as plain XML with `quick-xml` (version and license UNVERIFIED). | MIT | Mature | small | `xmp_toolkit` 1.12.1 (C++ SDK, MSVC needed on Windows, large) |
| PDF/A conversion | lopdf fix-up: check embedded fonts, add sRGB OutputIntent, add XMP `pdfaid`, remove JS, encryption, and launch actions. Optional external Ghostscript. | MIT. Ghostscript AGPL-3.0, separate process only. sRGB ICC profile license UNVERIFIED. | Own code, new | small | `krilla` 0.8.2 (creates PDF/A from scratch, cannot convert). Bundled Ghostscript (AGPL, size). |
| PDF/A validation | veraPDF 1.30.4, pinned in `scripts/conformance/verapdf.env` and installed by `scripts/conformance/install-verapdf.sh`. Run by `scripts/verapdf-check.sh` and the `conformance` job. | GPL-3.0-or-later OR MPL-2.0 | Reference validator | Developer machine and CI | none |
| Output check | qpdf 12.4.2 `--check` in CI | Apache-2.0 | Mature | CI only | none |
| Redaction | Own lopdf content stream walker, image pixel fill, full rewrite with lopdf. Rasterize with pdfium as fallback. | as above | Own code, new | none | Black boxes only (leaves text in the file) |
| Settings schema (planned) | `schemars` 1.2.3 in Rust, not a dependency of any workspace crate yet. zod 4.6.7 in the frontend. A contract test that compares both is planned. | MIT, MIT | Mature | small | Hand-written JSON Schema (drifts) |
| Errors | `thiserror` 2.0.21 | MIT OR Apache-2.0 | Mature | none | `anyhow` in libraries (loses error codes) |
| Updater | `tauri-plugin-updater` 2.14.1 with minisign | Apache-2.0 OR MIT | Mature | small | none |
| Other plugins | Used: `tauri-plugin-dialog` 2.8.4, `tauri-plugin-single-instance` 2.5.5, `tauri-plugin-opener` 2.7.3, `tauri-plugin-process` 2.4.0. Planned, not a dependency: `tauri-plugin-window-state` 2.5.0, `tauri-plugin-log` (version UNVERIFIED). | Apache-2.0 OR MIT | Mature | small | `tauri-plugin-fs` 2.7.1 (core does all file IO, see [architecture.md](architecture.md#10-security)) |

## Print

Status: not implemented. `app_print` calls the WebView print path. The table below is the planned design.

| Option | Crate or API | License | Output | Verdict |
|---|---|---|---|---|
| macOS PDFKit | `objc2-pdf-kit` 0.3.2, `PDFDocument::printOperationForPrintInfo_scalingMode_autoRotate` | Zlib OR Apache-2.0 OR MIT | Vector, native dialog | **Chosen** for macOS |
| Windows GDI | `windows` 0.62.2 (`PrintDlgEx`, `StartDoc`, `StretchDIBits`, feature names UNVERIFIED) plus pdfium bitmaps | MIT OR Apache-2.0 | Raster, native dialog | **Chosen** for Windows |
| Linux GTK | `gtk` 0.19.0 `PrintOperation` plus pdfium bitmaps on cairo. Same `gtk` version as `wry` 0.58.2. | MIT | Raster, GTK dialog | **Chosen** for Linux. `gtk` 0.19.0 has no `PrintUnixDialog` or `PrintJob`, so vector output through CUPS is not available. |
| WebView print | wry `WebView::print()`, "Launch print modal for the webview content" | Apache-2.0 OR MIT | Raster of a print-only page | Fallback. One code path, but page range applies to the DOM pages. |
| pdfium print | `pdfium-render` 0.9.6 has no print API. Raw `FPDF_RenderPage` to an `HDC` exists only on Windows. | MIT OR Apache-2.0 | Vector on Windows | Rejected for v1. Check again if raster quality fails on Windows. |

The print file comes from `annowltate-pdf` on every OS: lopdf writes edits, pdfium flattens annotations and fields (pdfium-render flatten API UNVERIFIED).
Effort: 300--500 lines per OS module (UNVERIFIED). Expect most of the work on Windows banding and Linux page setup.

## SyncTeX

| Option | Version | License | GPLv3 | Status | Verdict |
|---|---|---|---|---|---|
| `synctex-parser` (crates.io) | 0.1.3 | MIT | yes | Pure Rust. Forward and inverse queries. First release 2026-10-22, 3 versions. | **Preferred** if the M2 spike passes on `synctex/` |
| C `synctex_parser.c` (jlaurens/synctex), vendored and built with `cc` | 2024 | MIT-style permission notice | yes | Reference parser of TeX Live viewers. Needs zlib and a file path. | Fallback. Write the bytes to a temp file to keep the port byte based. |
| `retex-synctex` | 2.6.3 | CC0-1.0 | yes | Part of a TeX engine project. First release 2026-11-22. | Rejected. Too new, engine focus. |
| `synctex_sys` | 0.1.1 | MIT | yes | Bindings to `libsynctex`. No release since 2024-01. | Rejected. Stale, system library. |
| Own parser | none | GPL-3.0-only | yes | The format is line-based text. | Last fallback (size UNVERIFIED) |

Current code: `annowltate-synctex` uses its own parser (`SyncTexParser`), the last fallback in the table above. `flate2` 1.1.11 (MIT OR Apache-2.0) reads `.synctex.gz`. The evaluation of `synctex-parser` is still open.
Editor presets: VS Code `code --goto %f:%l:%c`. TeXstudio `texstudio %f --line %l:%c` (column syntax UNVERIFIED).

## Frontend

| Package | Version | License | Note |
|---|---|---|---|
| react, react-dom | 19.3.1 | MIT | |
| zustand | 5.1.0 | MIT | |
| zod | 4.6.7 | MIT | Runtime parsing of IPC payloads. `z.toJSONSchema` for the planned contract test (UNVERIFIED for all used types) |
| vite | 7.3.8 | MIT | Pinned to the `^7` range in `package.json`. |
| vitest | 3.2.7 | MIT | Pinned to the `^3` range in `package.json`. |
| typescript | 5.9.3 | Apache-2.0 | Range `^5`. The TypeScript 7 native compiler is not used. |
| eslint | 10.16 | MIT | Planned. Not installed. With `typescript-eslint` and `eslint-plugin-react-hooks` (versions UNVERIFIED) |
| dependency-cruiser | 18.9.0 | MIT | Planned. Not installed. `make arch` uses `scripts/arch` instead. |
| @tauri-apps/api | 2.12.5 | Apache-2.0 OR MIT | Range `~2.12.0`. |
| @tauri-apps/cli | 2.12.6 | Apache-2.0 OR MIT | Matches the `tauri` 2.12 line. `tauri` 2.12.7 is in `Cargo.lock`. |
| @tauri-apps/plugin-process, plugin-updater | 2.4.0, 2.14.1 | Apache-2.0 OR MIT | JavaScript bindings for the Rust plugins. |
| yaml | 2.9.1 | ISC (UNVERIFIED) | Reads `architecture/model.yaml` |
| webdriverio | not installed | MIT | Planned: with `tauri-driver` 2.2.0 (see [testing.md](testing.md#test-levels)) |

No UI component library. No i18n library. SaiLoR works without both.

## Build and release tools

| Tool | Version | License | Use |
|---|---|---|---|
| cargo-deny | 0.22.2 | MIT OR Apache-2.0 | Licenses, bans, advisories, sources. Replaces `cargo-audit`. |
| cargo-about | 0.9.3 | MIT OR Apache-2.0 | Used by `scripts/notices/generate.mjs`. Add manual entries for PDFium, Tesseract, Leptonica, tessdata. |
| cargo-cyclonedx | 0.5.10 | Apache-2.0 | Rust SBOM (`scripts/ci/sbom.sh`) |
| `npm sbom` | npm built-in | Artistic-2.0 | npm SBOM (CycloneDX output UNVERIFIED) |
| OpenFastTrace | 4.11.0 | GPL-3.0 | Planned. Not used yet. `make trace` runs `scripts/ci/req-trace.mjs`. |
| graphify (`graphifyy` on PyPI) | 0.9.105 | UNVERIFIED | Local code graph, see [graphify.md](graphify.md) |
| reportlab | 5.1.2 | BSD | Planned for fixture generation. No script in `scripts/fixtures` imports it. |
| qpdf | 12.4.2 | Apache-2.0 | Fixture generation and output checks |
| MuPDF `mutool` | from the CI runner package (version UNVERIFIED) | AGPL-3.0 | CI only, separate process. Round-trip render and `mutool show` checks. Never linked or shipped. |
| poppler `pdftoppm`, `pdfinfo` | from the CI runner package (version UNVERIFIED) | GPL-2.0 or GPL-3.0 (SPDX UNVERIFIED) | CI only, separate process. Render compare. Never linked or shipped. |
| pdf.js (`pdfjs-dist`) | 6.5.438 | Apache-2.0 | Planned, CI only. The Node script that renders pages and lists annotations does not exist yet. Not in the app bundle. |

## Open questions

| Question | Check in |
|---|---|
| Which `pdfium_NNNN` feature of `pdfium-render` matches an available bblanchon release? | M0 |
| Does `pdfium-render` expose annotation flag setters and form field setters? | M1, M4 |
| Does the non-V8 bblanchon build include XFA? (No XFA is wanted.) | M0 |
| Does the Tesseract CLI run on `macos-15` for x86_64 and on `ubuntu-22.04-arm`? | M0 |
| Does GitHub render the Mermaid `flowchart` diagrams in `docs/architecture/c4.md`? | M0 |
| Which sRGB ICC profile has a GPL-compatible license? | M7 |
| Which Ghostscript versions does the external option support? | M7 |
| Does `synctex-parser` 0.1.3 accept bytes and match the C parser on the `synctex/` fixture? | M2 |
| Does `pdfium-render` expose page flatten for the print file? | M2 |
| Does the Windows GDI raster print meet quality at 300 dpi in bands? | M2 |
| Does lopdf `IncrementalDocument` report object offsets for a byte-range patch? | M3 |
| Which licenses apply to annotated sample files made with Acrobat, Preview, Okular, Foxit, and Zotero? | M3 |
