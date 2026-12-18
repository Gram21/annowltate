# Testing

Test levels, fixtures, and benchmarks. Requirement `Verification` fields name a method from [index.md](../requirements/index.md#fields). This file defines how each method runs.

## Test levels

| Method | Tool | Where | Runs in |
|---|---|---|---|
| Unit (Rust) | `cargo test` | `#[cfg(test)]` modules in each crate and in `src-tauri`. Port tests use fakes, for example `FakeStore` in `crates/domain/src/components.rs`. | `test` job |
| Unit (TS) | `vitest` | `src/**/*.test.ts` and `*.test.tsx` for `model`, `state`, and `ui`. Also `scripts/**/*.test.mjs`. | `web` job |
| Property | `proptest` (planned, not installed; license MIT OR Apache-2.0, UNVERIFIED) | Domain crate | Planned `test` job |
| Integration | `cargo test --test '*'` against the real pdfium binary and real files | `crates/*/tests/` | `test` job on all 4 runners. Planned: `integration` job on all 5 targets. |
| Golden | Integration test with image compare | `crates/pdf/tests/golden/` (planned) | Planned. Linux x64 only. |
| E2E | WebdriverIO 10.2.0 plus `tauri-driver` 2.2.0 | `e2e/` (planned) | Planned `e2e` job on Linux and Windows |
| E2E smoke (macOS) | Probe build like SaiLoR: the app runs a scripted session and writes a report | `e2e/probe/` (planned) | Planned `e2e-macos` job |
| Benchmark | Ignored tests in `crates/pdf/tests/perf.rs` and `crates/pdf/tests/perf_scenarios.rs` that report medians. Planned: `criterion` (license MIT OR Apache-2.0, UNVERIFIED) and timed probe runs for app start and first page. | `crates/pdf/tests/perf.rs`, `crates/pdf/tests/perf_scenarios.rs`, `e2e/probe/` (planned) | Manual on the reference machine. CI does not run them yet. |
| External | veraPDF, pinned (see [Pinned veraPDF](#pinned-verapdf)) | `scripts/verapdf-check.sh` (manual) | `conformance` job runs veraPDF through `scripts/conformance/run.sh` on every `pdfa-*.pdf` output. |
| External (conformance) | qpdf, MuPDF `mutool`, poppler `pdftoppm`, veraPDF as separate processes. pdfium and pdf.js are planned. | `scripts/conformance/run.sh` | `conformance` job in `ci.yml`, Linux x64. Missing qpdf, `mutool`, or `pdftoppm` skip locally and fail when `CI=true`. A failed veraPDF install skips locally and fails when `CI=true`. |
| Inspection | Review checklist in the pull request template. Planned: `.github/pull_request_template.md`. The file does not exist yet. | | Review |
| Manual | Scripted steps in `docs/release-checklist.md` | `docs/release-checklist.md` | Before each release |

## Pinned veraPDF

The pin is in `scripts/conformance/verapdf.env`. `scripts/conformance/install-verapdf.sh` installs it into `target/verapdf/<version>/verapdf`. It prints the binary path.

| Field | Value |
|---|---|
| Version | 1.30.4 |
| Line | Stable (`rel/1.30/`). veraPDF publishes no LTS line. Even minor versions are stable. Odd minor versions are development builds. |
| Artifact | `verapdf-greenfield-1.30.4-installer.zip` from `https://software.verapdf.org/rel/1.30/` |
| SHA-256 | Computed by the maintainer from the download. veraPDF publishes no checksum file. |
| Signature | Detached GPG `.asc` file. Key fingerprint `13DD 102B 4DD6 9354 D12D E5A8 3184 8632 78B1 7FE7`. |
| Java | Docs example runs on Java 17. CI uses Temurin 17. The maintainer ran 1.30.4 locally on Java 27. |
| Install | CLI only, unattended, through an IzPack auto-install XML. The CLI needs no GUI. |

Warning: Do not pin a development build for CI. Development builds are prototypes without support.

Warning: Do not change `VERAPDF_SHA256` without checking the GPG signature first.

To bump veraPDF, complete these steps:

1. Open `https://software.verapdf.org/rel/` and choose the newest even minor directory.
2. Open that directory and note the newest `verapdf-greenfield-<version>-installer.zip`.
3. Download the zip and its `.asc` file into an empty directory.
4. Run `shasum -a 256 <zip>` and copy the hash.
5. Import the veraPDF key, then run `gpg --verify <zip>.asc <zip>`. Continue only if the result is `Good signature` with the fingerprint above.
6. Set `VERAPDF_VERSION`, `VERAPDF_URL`, and `VERAPDF_SHA256` in `scripts/conformance/verapdf.env`.
7. Run `scripts/conformance/run.sh`. Expect `PASS` lines and `conformance: all run checks passed`.
8. Commit the changed `verapdf.env` in its own commit.

## Property tests

Planned. No property test exists, and `proptest` is not a dependency.

| Property | Crate |
|---|---|
| Page operations: any sequence followed by its inverse sequence gives the original page list | `annowltate-domain` |
| Annotation round trip: write with lopdf, read back, compare model | `annowltate-pdf` |
| Save then reload gives the same model and the same text per page | `annowltate-pdf` |
| Path authorization: no path outside the session set passes, including `..`, symlinks, and case variants | `src-tauri` |
| Undo log: `apply` then `invert` restores the document for every edit type. Depends on the planned `EditLog` ([architecture.md](architecture.md#9-undo-and-redo)). | `annowltate-domain` |

## Live reload tests

The planned `latex/` fixture contains `main.tex` and `rebuild.py`. It does not exist yet. The script simulates a LaTeX rebuild without a TeX installation.

| Mode | Behavior | Requirements |
|---|---|---|
| `in-place` | Open the PDF, write 3 chunks with 50 ms pauses, close | LIV-20, LIV-30, LIV-70 |
| `truncate` | Truncate to 0 bytes, wait 200 ms, write the full file | LIV-70 |
| `rename` | Write a temp file, rename over the PDF | LIV-80 |

Each mode runs 50 times while the document is open. The test fails if a write fails or if the final view shows other content than the last version.
The tests run on all 5 targets. Windows is the critical target.

## Golden images

| Rule | Value |
|---|---|
| Render DPI | 96 |
| Compare | Per-pixel difference in RGB. Fail if more than 0.1 % of pixels differ by more than 16 of 255. |
| Platform | Linux x64 only, with the pinned pdfium version from `pdfium.lock` |
| Update | Planned: `make golden-update` writes new references. No such target exists yet. Review the diff images before commit. |
| Storage | Planned: PNG files in `crates/pdf/tests/golden/ref/`. Diff images are CI artifacts only. |

## Output checks

The `conformance` job runs `scripts/conformance/run.sh`. The script writes the save-path outputs to `target/conformance/` with `crates/pdf/tests/conformance_outputs.rs`. It covers annotate, form fill, redact, page ops, and metadata. PDF/A output is `pdfa-candidate-2b.pdf`, `pdfa-candidate-2u.pdf`, and `pdfa-javascript-2b.pdf`. Signing is not covered because the pdf crate has no cryptographic signing. The script runs:

1. `qpdf --check` and `mutool info` on every file (REQ-NFR-90, REQ-NFR-240). `pdftoppm` renders page 1 of every file (REQ-NFR-240).
2. veraPDF on every file whose name starts with `pdfa-` (REQ-PDA-20, REQ-PDA-40).
3. Planned. The redaction check on every file whose name starts with `redacted-` (REQ-PGE-250--290):
   1. Extract text with pdfium and with `qpdf --qdf` plus a raw byte search.
   2. Search for each secret string from `redact-secrets.pdf` in plain, hex, and UTF-16BE forms.
   3. Fail on any match.

## Annotation conformance

The `conformance` CI job in `ci.yml` runs the output checks above. The round-trip matrix below is planned and not present. REQ-ANN-260 and REQ-NFR-240 stay Planned until the matrix runs. REQ-ANN-150, REQ-ANN-200, the other REQ-ANN-210--270 items except REQ-ANN-260, REQ-FRM-50, and REQ-FRM-190 are Implemented.
Reference tools run as separate processes in CI only. The app never links or ships them ([technology-choices.md](technology-choices.md#build-and-release-tools)).

Round-trip matrix. Each row is one test. The writer creates the file, and the reader checks it.

| Writer | Reader | Check |
|---|---|---|
| annowltate | pdfium (without the overlay) | Golden render of the saved file |
| annowltate | MuPDF `mutool draw` | Render compare against the pdfium render |
| annowltate | pdf.js | Render compare and annotation list compare (`getAnnotations`) |
| annowltate | poppler `pdftoppm` | Render compare. A pixel diff above the golden threshold fails. |
| annowltate | `mutool show`, `qpdf --json` | Keys `/Subtype`, `/QuadPoints`, `/C`, `/CA`, `/Contents`, `/T`, `/NM`, `/M`, `/F`, `/AP`, `/Popup`, `/IRT` present and typed per ISO 32000 |
| annowltate | `qpdf --check`, veraPDF (PDF/A files only). Run by the `conformance` job. | No error |
| foreign fixtures | annowltate | Annotation list matches `qpdf --json`. Render matches the golden image (planned: no golden images exist yet). |
| foreign fixtures | annowltate, then save without edits | Unchanged annotation objects are byte equal (REQ-ANN-180) |
| foreign fixtures | annowltate edit, then pdf.js and `mutool` | Edited annotation shows the new color and comment. Other annotations stay unchanged. |

Rules:

1. The render compare uses the golden thresholds above at 96 dpi.
2. The test for REQ-ANN-250 copies the saved file alone into an empty folder before the render.
3. qpdf, `mutool`, and `pdftoppm` come from apt on `ubuntu-latest`. The job does not pin them. veraPDF is pinned in `verapdf.env`.

### Acrobat checklist

This is the manual test for REQ-NFR-250. Run this checklist before each release with the free Adobe Acrobat Reader on macOS or Windows.
Record the result in `docs/release-checklist.md`.
Status stays Planned until a release run records a pass.

1. Run `scripts/conformance/run.sh` on the release build. Open the files in `target/conformance/` in Acrobat. Also open `multipage.pdf` and `acroform.pdf` after an edit and save.
2. Check that each highlight, underline, strikeout, note, free text, and shape shows with the right color and opacity.
3. Open each comment. Check the author, date, and text.
4. Check that replies show under their parent comment.
5. Add a reply in Acrobat and save the file.
6. Open the file in annowltate. Check that the reply shows.
7. Open `acroform.pdf` after a save in annowltate. Check that all field values show without a click.
8. Close an unchanged file. Check that Acrobat does not ask to save.

## SyncTeX tests

The fixture `fixtures/synctex/` holds `main.tex`, `chapter.tex` (included with a relative path), `main.pdf`, and `main.synctex.gz`.
Someone made them once with `pdflatex -synctex=1`. No script exists. CI does not run TeX. The files are committed with their SHA-256 in `fixtures/SHA256SUMS`.

| Test | Method | Requirements |
|---|---|---|
| Forward query gives the expected page and box for known lines (`forward_gives_the_first_box_of_the_line`) | Unit on `SourceMap` | SYN-10, SYN-40 |
| Inverse query finds the innermost box at a point (`inverse_finds_the_innermost_box_at_a_point`) | Unit on `SourceMap` | SYN-50 |
| Source paths resolve against the PDF folder and normalize `.` and `..` (`source_paths_are_resolved_against_the_pdf_folder`, `source_comparison_normalizes_dot_segments`) | Unit | SYN-100 |
| Plain `.synctex` and `.synctex.gz` give the same results (`plain_and_gzip_files_give_the_same_answer`) | Unit | SYN-90 |
| A truncated copy gives a notice, not a crash (`truncated_file_is_reported_as_damaged`) | Unit | SYN-130 |
| The editor runs with file and line (`inverse_hit_on_the_fixture_runs_the_editor_with_file_and_line`, `src-tauri/src/synctex.rs`). Planned: an editor stub with a file name that contains `;`, `$()`, and spaces, which must stay one argument. | Unit, planned E2E | SYN-50, SYN-80 |

## Print tests

Planned. The print file and the native dialog are not implemented. Print uses the WebView path ([architecture.md](architecture.md#15-print)).

| Test | Method | Requirements |
|---|---|---|
| The print file has annotations and form values flattened. A `pdftoppm` render of the print file matches the app render. | Integration | VIW-370 |
| The page list for a selection keeps the order and drops duplicates | Unit | VIW-380 |
| The native dialog shows and prints to a PDF printer on each OS | Manual | VIW-360 |

## Tab tests

`model/tabs.ts` has unit tests for open, close, reorder, pin, groups, collapse, move, and reopen (REQ-TAB-30--120).
Planned: E2E tests for drag and session restore on Linux and Windows.
REQ-TAB-190: the render actor tests cover the handle limit and the unsaved-rotation exception. No tile cache exists, so the planned tile-budget test is not written.

## Fuzzing

`cargo-fuzz` (license UNVERIFIED) targets the load path: bytes in, `DescribeDocument` out.
Planned: the seed corpus is `fixtures/*.pdf` plus `broken-xref.pdf`. Planned: CI runs 5 minutes per week. No fuzz target or job exists yet. Crashes become regression fixtures in `fixtures/malformed/`.

## Fixture corpus

All fixtures live in `fixtures/`. Files in the Planned table do not exist yet. They include `latex/`.
The scripts in `scripts/fixtures/` write the committed files named in the Source column. Most use the Python standard library only. `scanned_en_de.py` needs Pillow and a TrueType font. Run a script from the repository root with `python3 scripts/fixtures/<script>.py fixtures`.
`large_1000p.py` writes generated files, not committed ones. Run `python3 scripts/fixtures/large_1000p.py target/fixtures [pages]` to write `target/fixtures/large-<pages>p.pdf`. The default is 1000 pages. The performance tests generate the file on first use. See [Engine performance tests](#engine-performance-tests).
The other committed files have no generator script.
Committed files are listed in `fixtures/SHA256SUMS`. `make fixtures-check` verifies the hashes. It does not regenerate files.

Committed fixtures:

| File | Content | Source | Used by |
|---|---|---|---|
| `multipage.pdf` | 4 pages, Letter | Committed | Most VIW, CFG, PLT tests |
| `outline.pdf` | 2 pages with an outline | Committed | VIW tests, robustness tests |
| `paper-a.pdf` | 1 page | Committed | PDF/A and robustness tests |
| `encrypted.pdf` | RC4 128-bit (PDF `/V 2`, `/R 3`), user password `annowltate` | Committed | VIW-70 |
| `encrypted-aes256.pdf` | AES-256 (PDF `/V 5`, `/R 6`), user password `annowltate`, same pages as `encrypted.pdf` | `qpdf --encrypt annowltate <owner> 256 --` on the decrypted `encrypted.pdf` | VIW-70 |
| `javascript-launch.pdf` | `OpenAction` JavaScript, a `Launch` action, an `http` URI, a `file://` URI | `scripts/fixtures/javascript_launch.py` | VIW-270, NFR-100, NFR-110 |
| `pdfa-candidate-embedded.pdf` | Type 3 font, RGB image with `Interpolate`, link without print flag, Info dates | `scripts/fixtures/pdfa_candidates.py` | PDA-10--60 |
| `pdfa-candidate-unembedded.pdf` | Helvetica not embedded, transparency group, document JavaScript | `scripts/fixtures/pdfa_candidates.py` | PDA-10, PDA-40, PDA-50 |
| `acroform.pdf` | Text field, multiline field, check box, radio group, combo box, list box, one unsigned signature field | `scripts/fixtures/forms.py` | FRM-10--80 |
| `acroform-needappearances.pdf` | `acroform.pdf` with `/NeedAppearances true` and no `/AP` on text and choice fields | `scripts/fixtures/forms.py` | FRM-190, FRM-200 |
| `acroform-buttons-needappearances.pdf` | Check box, radio group and push button with `/NeedAppearances true` and no `/AP` | `scripts/fixtures/forms.py` | FRM-190, FRM-200 |
| `xfa-stub.pdf` | AcroForm with a synthetic `/XFA` entry and one text field | `scripts/fixtures/forms.py` | FRM-60 |
| `annotated-foreign.pdf` | `Highlight`, `Text`, `FreeText`, `Square`, `Circle`, `Ink`, `Link`, and one `FileAttachment`. Author `Other`. | `scripts/fixtures/forms.py` | ANN-160--180, PLT-70--100 |
| `annotated-acrobat.pdf` | Highlight with popup, reply with `/IRT`, sticky note, ink, stamp. Imitates Acrobat output. Not written by Acrobat. | `scripts/fixtures/foreign_tools.py` | ANN-260 |
| `annotated-preview.pdf` | Highlight, underline, note, square with `/IC`, circle. Imitates Preview output. | `scripts/fixtures/foreign_tools.py` | ANN-260 |
| `annotated-okular.pdf` | Highlight, note, inline note (`FreeTextCallout`), ink. Imitates Okular output. | `scripts/fixtures/foreign_tools.py` | ANN-260 |
| `annotated-foxit.pdf` | Highlight with reply, typewriter text (`FreeTextTypeWriter`), square, circle, line. Imitates Foxit output. | `scripts/fixtures/foreign_tools.py` | ANN-260 |
| `annotated-zotero.pdf` | Two highlights and a note with popup. Imitates Zotero output. | `scripts/fixtures/foreign_tools.py` | ANN-260 |
| `mupdf-annotated.pdf` | Highlight, underline, text note, ink, square, circle, free text, with `/T` and `/Contents`. Written by MuPDF through PyMuPDF. See [fixtures/README.md](../../fixtures/README.md). | `scripts/fixtures/mupdf_annotated.py` | ANN-260 |
| `latex-annotated.pdf` | Text note and square from `\pdfannot`. Written by pdfTeX. See [fixtures/README.md](../../fixtures/README.md). | `scripts/fixtures/latex_annotated.tex` | ANN-260 |
| `mixed-pages.pdf` | 4 pages: A4 portrait, Letter, A3 landscape, A4 with `/Rotate 90` | `scripts/fixtures/mixed_pages.py` | ANN-210, VIW-100, PGE-110, PGE-120 |
| `metadata.pdf` | Tagged, claims PDF/A-2B in XMP, Info and XMP differ in title and author | `scripts/fixtures/metadata.py` | MET-20, MET-30 |
| `scanned-en-de.pdf` | 2 Letter pages, 300 dpi gray image per page, English and German text, no text layer. Digital render, not printed and scanned. | `scripts/fixtures/scanned_en_de.py` | OCR-40, OCR-50, OCR-90 (`crates/ocr/tests/scanned_en_de.rs`) |
| `scanned-en-de.txt` | Ground truth text for `scanned-en-de.pdf`. Same strings as the rendered lines. | `scripts/fixtures/scanned_en_de.py` | OCR-50 |
| `synctex/` | `main.tex`, `chapter.tex`, `main.pdf`, `main.synctex.gz` | Made once with `pdflatex -synctex=1` | SYN tests |

Planned fixtures:

| File | Content | Source | Used by |
|---|---|---|---|
| `latex/` | `main.tex`, a prebuilt `main.pdf` in 2 versions, `rebuild.py` with 3 modes | Generated | LIV tests, NFR-40 |
| `signed.pdf` | One PAdES digital signature | Generated with pyHanko (license UNVERIFIED). If the license fails, use a self-made test certificate and a short Rust test helper. | SIG-130 |
| `signature-photo.jpg` | Phone photo of a pen signature on paper, uneven light | Own photo of a fake signature. Committed. | SIG-10--50 |
| `signature-photo.mask.png` | Ground truth ink mask for `signature-photo.jpg` | Hand-made | SIG-20 |
| `broken-xref.pdf` | Valid content with a damaged cross-reference table | `multipage.pdf` with offsets changed by script | VIW-80, NFR-80 |
| `redact-secrets.pdf` | The secret `SECRET-4711` in page text, a vector path, an image, an annotation, metadata, and an earlier incremental revision | Generated, then incremental update with qpdf | PGE-200--240. The PGE-250--310 tests build their pages in code in `crates/pdf/src/redact.rs` and `crates/pdf/src/lib.rs`. |
| `incremental-revisions.pdf` | 3 incremental updates | Generated, then qpdf | ANN-180, SIG-130 |

External corpora (veraPDF corpus CC BY 4.0, pdf.js test files with per-file licenses UNVERIFIED) are not committed. A weekly CI job may download the veraPDF corpus for extra PDF/A checks. No such job exists.

## Benchmarks

### Reference machine

| Property | Value |
|---|---|
| Device | MacBook Air M1, 8 GB RAM, macOS 15 |
| Power | On mains power, no other apps open |
| Build | Release build of the tagged version |
| Runs | 10 runs. Report the median. The first run is a warm-up and is dropped. |

The M1 Air is a low-end Apple silicon device in 2026. A second reference (Windows x64, 4 cores, 8 GB) is an open item in [ASSUMPTIONS.md](../../ASSUMPTIONS.md).

Warning: The timings measured so far came from a MacBook Pro with an M3 Pro, not from the M1 Air reference device. Do not read them as M1 Air results. Record the measured machine with each result.

### Measurements

| Requirement | Metric | Method |
|---|---|---|
| NFR-10 | Process start to first window paint | Probe build writes timestamps |
| NFR-20 | `doc_open` call to first tile drawn | Probe build, `multipage.pdf`, `large-1000p.pdf` |
| NFR-30 | Scroll end to all visible tiles at full scale | Probe build scrolls to 20 random pages in `large-1000p.pdf` |
| NFR-40 | File change event to reloaded tile drawn | Planned: `latex/` rebuild, 100-page version. The engine test `perf_reload_100_pages` reopens `large-100p.pdf` as a new revision and renders page 50. |
| NFR-50 | Peak resident memory | Process peak RSS from `getrusage`, read by `perf_memory_1000_pages` after 20 page jumps |
| NFR-60 | Installer size | `tauri-build` job reports file sizes |
| Render core | Tiles per second at zoom 100 % and 400 % | Planned: `criterion` in `annowltate-pdf`. No bench exists yet. |

The probe build in the rows for NFR-10 to NFR-30 is planned. `e2e/probe/` does not exist yet. The `tauri-build` job for NFR-60 is planned.
Planned: results go to `docs/benchmarks/<version>.md`. That directory does not exist yet. Planned: a regression above 20 % against the last release blocks the release.

### Engine performance tests

The tests in `crates/pdf/tests/perf.rs` measure the PDF engine. They do not start a window. They are ignored by default. Run them from the repository root:

```
cargo test -p annowltate-pdf --release --test perf -- --ignored perf_ --nocapture
```

| Test | Requirement | Measures |
|---|---|---|
| `perf_first_page` | NFR-20 | `open` and the first tile of `large-1000p.pdf` at scale 1.0 |
| `perf_tile_after_jump` | NFR-30 | 2x2 tiles at scale 2.0 after 20 page jumps |
| `perf_reload_100_pages` | NFR-40 | Reopen of `large-100p.pdf` and the tile of page 50 |
| `perf_memory_1000_pages` | NFR-50 | Process peak RSS after the page jumps (Unix only) |
| `perf_viewing_during_ocr` | OCR-80 | Tile latency while Tesseract recognizes `scanned-en-de.pdf` |

Each timed test drops one warm-up run and reports the median. Each test asserts `threshold x margin`.

| Variable | Value | Use |
|---|---|---|
| `ANNOWLTATE_PERF_MARGIN` | Default `2.0` | Shared CI runners. Set `1` to assert the requirement thresholds exactly. |

Warning: other processes on the host change the timings. Check the load average before you record a result.
Warning: `ru_maxrss` is a process high-water mark. Run `perf_memory_1000_pages` alone for a figure without earlier tests: `-- --ignored perf_memory`.
The OCR tests need an installed Tesseract. Set `ANNOWLTATE_OCR_DIR` to the OCR folder. Without it, the `scanned_en_de` test in `crates/ocr/tests` skips. `perf_viewing_during_ocr` fails.
The CI workflow does not run these tests yet.

### Scenario timings

The tests in `crates/pdf/tests/perf_scenarios.rs` time single engine operations. They assert nothing. Use them to compare a change against a baseline. Run them from the repository root:

```
cargo test -p annowltate-pdf --release --test perf_scenarios -- --ignored --nocapture --test-threads=1
```

| Test | Measures |
|---|---|
| `scenarios_open_and_render` | `open` of 1000, 100 and 1 pages. Tiles at scale 1.0 and 2.0. |
| `scenarios_text` | Page text of one page and of all pages. Hit test, line rectangles, word bounds. Short and long search. Links and outline. |
| `scenarios_edit` | `save`, `add_annotation`, one annotate commit, `list_annotations`, `all_form_fields`, undo reopen. |

Each scenario runs once as warm-up. Then it runs `ANNOWLTATE_PERF_RUNS` times (default 5) and prints the median and the maximum as `SCENARIO <name> median X ms max Y ms n=N`.

