# annowltate: Software Requirements

These requirements describe annowltate. The status of each requirement shows if code implements it.
New requirements start with the status `Planned`.
The format follows SaiLoR (`docs/requirements/` in the SaiLoR repository).
The format adds the fields `Priority` and `Verification`.

## Files

| File | Prefix(es) | Scope |
|---|---|---|
| [viewing.md](viewing.md) | REQ-VIW, REQ-LIV | Open, render, zoom, view modes, navigation, links, history, search, print, live reload without held file handles |
| [tabs.md](tabs.md) | REQ-TAB | Tabs, named and colored tab groups, pinned tabs, detach, reopen, session restore |
| [synctex.md](synctex.md) | REQ-SYN | SyncTeX forward and inverse search, editor command, SyncTeX files |
| [annotations.md](annotations.md) | REQ-ANN | Highlights, underline, strikeout, colors, comments, sticky notes, annotation list, ISO 32000 conformance |
| [forms-and-drawing.md](forms-and-drawing.md) | REQ-FRM | AcroForm filling, free text, rectangles, ellipses, `/NeedAppearances` |
| [signatures.md](signatures.md) | REQ-SIG | Signature images, background removal, signature library, placement, PAdES later |
| [page-ops.md](page-ops.md) | REQ-PGE | Reorder, delete, insert, merge, split, extract, rotate, redact |
| [ocr.md](ocr.md) | REQ-OCR | Text recognition for scanned pages |
| [metadata-and-pdfa.md](metadata-and-pdfa.md) | REQ-MET, REQ-PDA | Metadata display and edit, PDF/A check and conversion |
| [ui-customization.md](ui-customization.md) | REQ-CFG | Theme, language, toolbar, menu, shortcuts, profiles, settings dialog |
| [platform.md](platform.md) | REQ-PLT | Supported systems, macOS menu, installers, save, close guard, update, about |
| [non-functional.md](non-functional.md) | REQ-NFR | Performance, reliability, security, maintainability, accessibility, privacy, interoperability |

## ID scheme

| Rule | Example |
|---|---|
| Format `REQ-<AREA>-<N>` with a three-letter area code | `REQ-VIW-130` |
| Numbers go in steps of ten | `10`, `20`, `30` |
| Insert a new requirement between two others with a free number | `REQ-VIW-135` |
| Never reuse or renumber a published ID | Set `Status: Dropped` instead |
| OFT form is lowercase with revision 1 | `req~viw-130~1` |

## Fields

| Field | Values | Notes |
|---|---|---|
| Description | One EARS sentence with `shall` | Patterns below. One behavior per requirement. |
| Type | `Functional` or `Non-functional`, plus the ISO 25010 characteristic | Same labels as SaiLoR |
| Priority | `MUST`, `SHOULD`, `COULD` | MoSCoW without `WON'T`. Out-of-scope items go to [ASSUMPTIONS.md](../../ASSUMPTIONS.md). |
| Status | `Planned`, `Implemented`, `Dropped` | New entries start as `Planned`. Counts: 287 `Implemented`, 23 `Planned`, 1 `Dropped`. |
| Verification | Method plus fixture, then any verification gap | Methods below |

Status rule: `Status` says whether the code implements the requirement. Use `Implemented` when the feature exists in the code, even if a test or check is missing. Use `Planned` when the code does not implement the feature.
Exception: REQ-NFR-190 (`make trace`, `scripts/ci/nfr.test.mjs`) fails for an `Implemented` MUST requirement that lacks a test citation or a source citation, and caps uncited MUST requirements. Keep such a requirement `Planned` until the citations exist.
Verification gaps go in the `Verification` line. Write the method and fixture first, then `Gap:` with the missing checks. Older entries with a separate `Gap:` line move their text into `Verification` when the entry changes.

EARS patterns:

| Pattern | Template |
|---|---|
| Ubiquitous | The application shall ... |
| Event | When <trigger>, the application shall ... |
| State | While <state>, the application shall ... |
| Unwanted | If <condition>, then the application shall ... |
| Optional | Where <feature is present>, the application shall ... |

Verification methods and their OFT mapping:

| Method | Meaning | OFT `Needs` |
|---|---|---|
| Unit | Rust `cargo test` or `vitest` without the app shell | `impl, utest` |
| Integration | Rust test against real pdfium and real files | `impl, itest` |
| Golden | Render comparison against stored reference images | `impl, itest` |
| E2E | WebDriver test of the built app ([testing.md](../plan/testing.md)) | `impl, itest` |
| Benchmark | Timed run on the reference machine | `impl, itest` |
| External | Check with an external validator (veraPDF, qpdf) | `impl, itest` |
| Inspection | Review of code, config, or docs | `impl` |
| Manual | Scripted manual test before a release | `impl` |

## OFT conversion

No converter exists in this repository yet. Planned: port the SaiLoR converter (`scripts/oft/convert-requirements.py` in the SaiLoR repository) with three changes.

1. Read `Verification` instead of `Verified by` to derive `Needs` (table above).
2. Add `Priority` to `Tags`.
3. Keep `Status`, `Type`, and `Verification` text under `Comment:`.

Code cites requirement IDs in `///` doc comments and test descriptions, for example `/// REQ-OCR-40, REQ-OCR-50` in `crates/ocr/tests/scanned_en_de.rs`. No OFT tag format is in use yet.

## Fixtures

Verification names a file from the fixture corpus in `fixtures/`. [testing.md](../plan/testing.md#fixture-corpus) marks files that do not exist yet as planned.
[testing.md](../plan/testing.md#fixture-corpus) defines each file and its source.

## Glossary

| Term | Meaning |
|---|---|
| **Document** | One PDF file that the application has loaded. |
| **Source file** | The file on disk that a document was loaded from. |
| **View state** | Current page, zoom, view mode, and scroll offset of one tab. |
| **Tab** | One document in a window. One window holds many tabs. |
| **Tab group** | A named and colored set of tabs in one window. The user can collapse it. |
| **Pinned tab** | A tab that stays at the left of the tab bar and shows only its icon. |
| **Active tab** | The tab that the window shows now. All other tabs are background tabs. |
| **Session** | All windows, tabs, groups, and view states at the moment the application quits. |
| **Live reload** | Automatic reload of a document after its source file changes on disk. |
| **Settle interval** | Time a source file must stay unchanged before a live reload starts. Default 300 ms. |
| **Good version** | The last content of a source file that the application parsed without error. |
| **Held handle** | An operating system file handle that stays open after a read or write completes. |
| **Edit** | A change by the user that the application has not saved yet. |
| **Dirty** | A document has at least one edit. |
| **Annotation** | A PDF annotation object as defined in ISO 32000. |
| **Appearance stream** | The `/AP` form XObject that draws an annotation or a field. Viewers that ignore the annotation dictionary draw this stream. |
| **Overlay** | The SVG layer that draws editable annotations during editing. It is UI only and is never saved. |
| **Foreign annotation** | An annotation that another tool wrote. |
| **Markup** | A highlight, underline, or strikeout annotation on text. |
| **Sticky note** | A `Text` annotation shown as an icon with a comment. |
| **Shape** | A `Square` or `Circle` annotation. |
| **Signature image** | A raster image of a handwritten signature. It is not a cryptographic signature. |
| **Digital signature** | A cryptographic signature in a PDF signature field. |
| **PAdES** | ETSI profile for digital signatures in PDF. Out of scope for v1. |
| **Signature library** | Signature images that the user stored for reuse on this device. |
| **Redaction mark** | An area that the user marked for removal. It has no effect until the user applies it. |
| **Apply redaction** | Remove all content under redaction marks and write a new file. |
| **Incremental save** | Save that appends changed objects to the end of the source bytes. |
| **Full rewrite** | Save that writes a new file without earlier revisions. |
| **Command** | A named user action, for example `zoomIn`. Toolbar, menu, and shortcuts refer to commands. |
| **Profile** | A named set of toolbar layout, menu layout, and shortcuts. |
| **SyncTeX** | Data from the TeX engine that links source lines to PDF positions. Stored in `<name>.synctex.gz`. |
| **Forward search** | Jump from a source line in the editor to the matching PDF position. |
| **Inverse search** | Jump from a PDF position to the matching source line in the editor. |
| **Print file** | A temporary PDF with annotations, form values, and edits flattened into the page content. The application prints this file. |
| **Reference machine** | The hardware for benchmarks, defined in [testing.md](../plan/testing.md#benchmarks). |

## Coverage summary

| Area | Requirements |
|---|---|
| Viewing (VIW) | 61 (1 dropped: VIW-60) |
| Live reload (LIV) | 13 |
| Tabs (TAB) | 31 |
| SyncTeX (SYN) | 13 |
| Annotations (ANN) | 29 |
| Forms and drawing (FRM) | 20 |
| Signatures (SIG) | 14 |
| Page operations and redaction (PGE) | 26 |
| OCR (OCR) | 15 |
| Metadata (MET) | 7 |
| PDF/A (PDA) | 7 |
| UI customization (CFG) | 22 |
| Platform (PLT) | 15 |
| Non-functional (NFR) | 38 |
| **Total** | **311 (310 active)** |

Recount with `grep -h '^### REQ-' docs/requirements/*.md | wc -l` and `grep -h '^- \*\*Status:' docs/requirements/*.md | sort | uniq -c`. Update this table and the Counts line in the same commit.
