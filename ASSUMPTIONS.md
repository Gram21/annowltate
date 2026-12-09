# Assumptions

Assumptions behind the [requirements](docs/requirements/index.md) and the [plan](docs/plan/architecture.md).
Each entry has the assumption, the reason, the impact if it is wrong, and the default that applies until someone decides otherwise.
Record spike results here and update the affected entry.

## Scope

| # | Assumption | Why | Impact if wrong | Default |
|---|---|---|---|---|
| A1 | Cryptographic signing (PAdES) is out of scope for v1. Signature images are not digital signatures (REQ-SIG-120). Confirmed by the user. | Certificate handling, timestamps, and validation are a separate product. | New crate and UI, about one milestone | Out of scope for v1. Keep existing digital signatures valid (REQ-SIG-130). Keep the extension point open: port `SignatureProvider`, `SignatureField`, byte-range-aware incremental save ([architecture.md](docs/plan/architecture.md#17-signature-extension-point)). REQ-SIG-140 records the later crate. |
| A2 | XFA forms are out of scope. | XFA is deprecated in PDF 2.0. pdfium XFA builds are larger. | Users with XFA forms cannot fill them | Show a notice (REQ-FRM-60). Use the non-XFA pdfium build. |
| A3 | SyncTeX forward and inverse search is a SHOULD (REQ-SYN-10--130). Confirmed by the user. | LaTeX users write next to the live reload view. | Users switch between editor and viewer by hand | New crate `annowltate-synctex` in M2. A spike picks the parser ([technology-choices.md](docs/plan/technology-choices.md#synctex)). |
| A4 | Tabs and tab groups work like Firefox (REQ-TAB-10--210). REQ-VIW-60 is dropped. Confirmed by the user. | Users with many files want one window. | Users with many files get many windows | Tabs in M2. All windows share one process, one document registry, and one render actor ([architecture.md](docs/plan/architecture.md#14-tabs-and-windows)). |
| A5 | Printing is a MUST with the native OS dialog (REQ-VIW-360--380). Confirmed by the user. | The WebView print path renders HTML, not PDF pages. Native print needs per-OS code. | Print quality or effort differs per OS | Spike in M2, feature in M3. macOS prints vector by PDFKit. Windows and Linux print raster pages. Fallback: WebView print ([architecture.md](docs/plan/architecture.md#15-print)). |
| A6 | Document JavaScript never runs. | Security (REQ-NFR-100). Few legitimate uses in readers. | Forms with calculated fields show stale values | Non-V8 pdfium build |
| A7 | Mobile platforms are out of scope. | User listed desktop targets only. | none | Desktop only |
| A29 | Saved annotations and form values follow ISO 32000. The overlay is UI only (REQ-ANN-200--270, REQ-FRM-190). Confirmed by the user. | Other viewers must show the same content. | Annotations look different or are lost in other viewers | Planned `conformance` CI job, not yet in `ci.yml` ([testing.md](docs/plan/testing.md#annotation-conformance)) |

## Platforms and environment

| # | Assumption | Why | Impact if wrong | Default |
|---|---|---|---|---|
| A8 | Minimum macOS is 12 (REQ-PLT-10). | Tauri 2 and bblanchon pdfium binaries target it (pdfium minimum UNVERIFIED). | Users on macOS 11 cannot install | macOS 12. Confirmed by the user. |
| A9 | Minimum Windows is 10 version 1809 with WebView2 (REQ-PLT-20). | WebView2 runtime support floor | Older systems cannot run | Windows 10 1809. NSIS installer bootstraps WebView2. Confirmed by the user. |
| A10 | Minimum Linux is glibc 2.35 and WebKitGTK 4.1 (REQ-PLT-30). | Ubuntu 22.04 build runners set the glibc floor. Tauri 2 needs WebKitGTK 4.1. | Older distributions cannot run the deb, rpm, or AppImage | Build on `ubuntu-22.04` and `ubuntu-22.04-arm`. Confirmed by the user. |
| A11 | The reference machine is a MacBook Air M1 with 8 GB RAM ([testing.md](docs/plan/testing.md#reference-machine)). | Common low-end Apple silicon device | Performance targets mean less on Windows and Linux | Add a Windows x64 reference machine (4 cores, 8 GB) before 1.0 |
| A12 | A directory watch on Windows does not block writes, renames, or deletes of files in that folder. | `ReadDirectoryChangesW` opens the folder with share flags (UNVERIFIED for `notify` 9.0.0). | LaTeX rebuilds fail while a document is open (REQ-LIV-20) | Verify in M1. Fallback: polling only on Windows. |
| A13 | LaTeX tools write the PDF in place or by rename. | latexmk, pdflatex, and Tectonic behavior (UNVERIFIED per tool) | Reload misses a write pattern | Both patterns are tested ([testing.md](docs/plan/testing.md#live-reload-tests)) |
| A14 | Atomic save by rename is acceptable. | Prevents partial files (REQ-PLT-90). | Hard links break. Finder tags and custom Windows ACLs of the old file are lost. | Rename. Copy permission bits. Document the limit in the user guide. |
| A15 | Documents fit in memory. | No held handle needs a full read (REQ-LIV-10). | Files of several GB fail to open | Load into memory. Show an error above 2 GB (limit UNVERIFIED for pdfium). |
| A16 | OS code signing (Apple notarization, Windows Authenticode) starts in M8. | Costs and certificates are needed. | Preview users see OS warnings | Unsigned previews with updater signatures (minisign). Release notes explain the warning. |
| A17 | The updater uses GitHub Releases and `latest.json`, like SaiLoR. | Proven setup | none | GitHub Releases |

## Technology

| # | Assumption | Why | Impact if wrong | Default |
|---|---|---|---|---|
| A18 | `pdfium-render` 0.9.6 has a `pdfium_NNNN` feature that matches an available bblanchon release. | Default `pdfium_latest` binds API 8125. Release `chromium/8179` is newer. | Crashes or missing symbols at run time | Pin the matching pair in M0 |
| A19 | `pdfium-render` exposes form field setters. | Needed for REQ-FRM-10--30 | More lopdf code | Fallback: lopdf writes `/V` and appearance streams |
| A20 | Editable annotations can be hidden in pdfium without changing the saved file. | Overlay design ([architecture.md](docs/plan/architecture.md#annotations-during-editing)) | Double drawing or a slower overlay | Fallback: set `/F` with lopdf on a copy before pdfium loads it |
| A21 | The Tesseract CLI runs on all 5 targets. | The app runs the engine as a process (`TesseractCli`). No Rust binding is used. | No OCR on some targets | Decision: CLI instead of `tesseract-rs`. Fallback: `leptess` with vendored static libraries. |
| A22 | Downloaded OCR data (`tessdata_fast` eng and deu, about 5.6 MB) is accurate enough for REQ-OCR-50 (95 % of words). | Fast models trade accuracy for size. | Accuracy target fails | Measure in M6. Fallback: `tessdata_best` (bigger). |
| A23 | A lopdf fix-up converts typical candidates to PDF/A-2b. | No GPL-compatible converter library exists. | Few files convert | Convert only candidates that pass the pre-check (REQ-PDA-40). Optional external Ghostscript. |
| A24 | Raw pdfium object removal plus a full rewrite removes all redacted content. | `remove_object` in `pdfium-render` is not public. | Data leak | Byte search test in CI. Raster fallback (REQ-PGE-310). |
| A25 | GitHub renders Mermaid `flowchart` diagrams. | Mermaid flowchart support is established. | Diagrams show as code | Keep the Mermaid source readable in the repository |
| A26 | TypeScript 7.0.2 works with Vite 8.4.0. ESLint 10.16 is planned and not installed. | New native compiler | Toolchain errors | Check in M0. Fallback: last TypeScript 5.x. |
| A27 | `@tauri-apps/cli` 2.12.6 works with `tauri` 2.13.0. | The CLI version lags. | Build errors | Check in M0 |
| A28 | The zod 4 `z.toJSONSchema` output can be compared with `schemars` output. | Settings contract test | Test needs normalization | Compare after normalization. Fallback: compare sample documents. |
| A30 | `synctex-parser` 0.1.3 parses a `.synctex.gz` file from bytes. | The port takes bytes, so no file handle stays open (REQ-SYN-120). API UNVERIFIED. | Parser needs a path | Spike in M2. Fallback: C `synctex_parser.c` on a temp copy ([technology-choices.md](docs/plan/technology-choices.md#synctex)). |
| A31 | gtk 0.19 has `PrintOperation` but no `PrintUnixDialog`. Linux print is raster through cairo. | Checked on docs.rs on 2026-11-28. | Vector print on Linux needs a newer binding | Raster at printer resolution. Windows also prints raster through GDI. Print quality UNVERIFIED. |
| A32 | Planned: 8 background tabs keep open pdfium handles. Planned: tiles share a budget of 256 MB per window. No tile cache or handle limit exists yet. | Many tabs must not grow memory without limit (REQ-TAB-190). | Memory target fails or tab switch is slow | Measure in M2 with `large-1000p.pdf`. Tune the numbers. |
| A33 | The TeXstudio preset `texstudio %f --line %l:%c` selects the column. | Column syntax UNVERIFIED. | Inverse search jumps to the line start | Check in M2. Fallback: `texstudio %f --line %l`. |
| A34 | Hand-made foreign fixtures (Acrobat, Preview, Okular, Foxit, Zotero) can be committed. | The files hold only test content. Terms of the tools UNVERIFIED. | Fixtures must stay out of the repository | Record the source in `fixtures/pdf/SOURCES.md`. Fallback: a private fixture store for CI. |

## Licensing

annowltate is GPL-3.0-only. Every shipped part must be compatible with GPL-3.0-only. The CI gate is in [ci-cd.md](docs/plan/ci-cd.md#license-gate).

| Component | License | Compatible | Status |
|---|---|---|---|
| PDFium | BSD-3-Clause | yes | verified |
| PDFium third-party code: FreeType | FTL or GPL-2.0 | yes, via FTL (FSF lists FTL as GPLv3-compatible) | verified |
| PDFium third-party code: OpenJPEG, lcms2, zlib, abseil, HarfBuzz | BSD-2-Clause, MIT, Zlib, Apache-2.0, Old MIT | yes | verified |
| PDFium third-party code: libjpeg-turbo, libtiff | IJG and BSD-3-Clause, libtiff license | likely yes | UNVERIFIED |
| bblanchon/pdfium-binaries (build scripts) | MIT | yes | verified |
| pdfium-render, lopdf, notify, notify-debouncer-full, blake3, image, imageproc, tempfile, thiserror, schemars, Tauri and plugins | MIT, Apache-2.0, CC0-1.0, or dual | yes | verified |
| Tesseract, tessdata | Apache-2.0 | yes with GPLv3 | verified |
| Leptonica | BSD-2-Clause | yes | verified (upstream text at 1.87.0) |
| Tesseract dylibs bundled by `scripts/tesseract/vendor.sh` on macOS: libtiff 4.7.2, libjpeg-turbo 3.2.1, libpng 1.6.59, libwebp 1.6.0 (with libsharpyuv, libwebpmux), OpenJPEG 2.5.4, giflib 6.1.3, libarchive 3.8.11, zstd 1.6.0, LZ4 1.11.1, XZ Utils 5.8.4 (liblzma), libb2 0.98.1 | libtiff, libjpeg-turbo: libtiff license, IJG AND Zlib AND BSD-3-Clause; libpng-2.0; BSD-3-Clause; BSD-2-Clause; MIT; BSD-2-Clause; 0BSD; CC0-1.0; zstd: (BSD-3-Clause OR GPL-2.0-only) AND BSD-2-Clause AND MIT | yes | verified from Homebrew keg licence files, versions matched by dylib name. zstd BSD-2-Clause and MIT parts UNVERIFIED (no text in keg) |
| Tesseract and Leptonica built for Linux (apt 4.1.1) and Windows (choco) | Apache-2.0, BSD-2-Clause, dependencies unknown | likely yes | UNVERIFIED: notices list Tesseract per platform (macOS 5.5.5, Windows 5.5.3, Linux 4.1.1). They list Leptonica for macOS only. The Windows and Linux Leptonica versions and the Linux and Windows library dependencies are not listed. |
| React, zustand, zod, Vite | MIT | yes | verified |
| DejaVu Sans font (FreeText) | Bitstream Vera derived | likely yes | UNVERIFIED |
| sRGB ICC profile (PDF/A) | depends on source | open | UNVERIFIED |
| Ghostscript (optional, external) | AGPL-3.0 | Not bundled. The user installs it. annowltate calls it as a separate process. | verified license, version UNVERIFIED |
| ocrs model (rejected) | CC-BY-SA-4.0 | not on the allow list | rejected |
| veraPDF (CI and developer machines) | GPL-3.0-or-later or MPL-2.0 | not shipped | verified |
| qpdf, reportlab (CI and fixtures only) | Apache-2.0, BSD | not shipped | verified |
| mutool (MuPDF, CI only) | AGPL-3.0 | not shipped, not linked | verified |
| poppler `pdftoppm` (CI only) | GPL-2.0 or GPL-3.0 | not shipped, not linked | SPDX UNVERIFIED |
| pdfjs-dist 6.5.438 (CI only) | Apache-2.0 | not shipped | verified |
| objc2-pdf-kit (macOS print) | Zlib OR Apache-2.0 OR MIT | yes | verified |
| windows (Windows print) | MIT OR Apache-2.0 | yes | verified |
| gtk 0.19 (Linux print) | MIT | yes | verified |
| synctex-parser 0.1.3 | MIT | yes | verified |
| C `synctex_parser.c` (fallback) | MIT-style | yes | SPDX UNVERIFIED |
| flate2 | MIT OR Apache-2.0 | yes | verified |
| pyHanko (fixture `signed.pdf` only) | UNVERIFIED | not shipped | UNVERIFIED |
| graphify (developer tool) | UNVERIFIED | not shipped | UNVERIFIED |
| proptest, criterion, cargo-fuzz, quick-xml, yaml (npm) | UNVERIFIED | check before use | UNVERIFIED |
| Logo `assets/logo.svg`, `assets/logo-mark.svg` | Placeholder by the project owner | yes | Replace before 1.0 if needed. Icons are generated from `logo-mark.svg`. |

Caution: Apache-2.0 code is compatible with GPLv3 but not with GPLv2. Do not change the license to GPL-2.0.

## SaiLoR inconsistencies

The table of SaiLoR inconsistencies (S2-S14) was removed. It described SaiLoR code and docs, not this project. For code shared with SaiLoR, see [shared-ui.md](docs/plan/shared-ui.md).

## Review round 2 (user answers)

| ID | Decision |
|---|---|
| A34 | Confirmed: hand-made foreign fixtures may be committed. Record the source in `fixtures/pdf/SOURCES.md`. |
| A35 | Confirmed: AGPL `mutool` and GPL `pdftoppm` run in CI only, as interop checkers. They are not shipped. |
| A36 | Confirmed: VIW-60 stays Dropped. Tabs replace it. |
