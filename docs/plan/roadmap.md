# Roadmap

Nine milestones. Each milestone ends with a tagged build from `main`.
A milestone is done when every exit criterion holds and CI is green on all 5 targets.
Requirement IDs refer to [docs/requirements](../requirements/index.md). A range `VIW-10--80` means all IDs in that range.

## Overview

| Milestone | Goal | Release |
|---|---|---|
| M0 | Foundation and spikes | none |
| M1 | Viewer core and live reload | internal build |
| M2 | Navigation, view modes, search, tabs, SyncTeX | `v0.1.0` preview with updater |
| M3 | Annotations, save, print, ISO 32000 conformance | `v0.2.0` |
| M4 | Forms and drawing | `v0.3.0` |
| M5 | Page operations and signature images | `v0.4.0` |
| M6 | Redaction and OCR | `v0.5.0` |
| M7 | Metadata and PDF/A | `v0.6.0` |
| M8 | Customization profiles, hardening | `v1.0.0` |

## M0: Foundation

| Work item | Exit criterion |
|---|---|
| Scaffold: Cargo workspace with the crates of [architecture.md](architecture.md#rust-crates), Vite app with the 4 layers, `Makefile` with `help` | `make ci` passes on an empty app |
| CI skeleton ([ci-cd.md](ci-cd.md)) | All `ci.yml` jobs run. Release dry run builds 5 unsigned bundles. |
| `pdfium.lock` and `scripts/pdfium/fetch.sh` | Fetch verifies SHA-256 and attestation on all 5 runners. `pdfium-render` feature matches the binary API. |
| Spike: `tesseract-rs` build on 5 runners. Outcome: not used. The Tesseract CLI was chosen. | Builds, or the fallback decision is recorded in [ASSUMPTIONS.md](../../ASSUMPTIONS.md). Recorded: CLI approach ([technology-choices.md](technology-choices.md#hard-features)) |
| Fixture corpus ([testing.md](testing.md#fixture-corpus)) | `make fixtures-check` passes. SHA-256 list committed in `fixtures/SHA256SUMS`. |
| OFT converter and planned `trace` job ([ci-cd.md](ci-cd.md#ciyml)) | Trace report runs. It may fail on missing tags until M1. |
| `architecture/model.yaml`, `scripts/arch/c4.mjs` | NFR-170, NFR-180 |
| i18n and theme skeleton | CFG-40, CFG-70, CFG-80. Theme tokens exist. |
| License gate, SBOM, About text | NFR-200 |
| graphify setup ([graphify.md](graphify.md)) | `make setup` installs hooks. A commit triggers a code-only rebuild. |
| App icons from `assets/logo-mark.svg` | Icons exist for all bundles |

## M1: Viewer core and live reload

| Work item | Exit criterion |
|---|---|
| Open, render, zoom, continuous mode | VIW-10, VIW-30, VIW-70--150 (VIW-60 dropped) |
| Render spike: raw RGBA against PNG and WebP over `owl://` | Format chosen and recorded. NFR-20 and NFR-30 measured. |
| Overlay spike: hide editable annotations in pdfium | Approach chosen and recorded |
| Live reload | LIV-10--130, NFR-40 |
| Windows watch check | LIV-20 and LIV-80 pass on `windows-latest` with the `latex/` script in all 3 modes |
| Command registry (data-driven) with default toolbar and menu | NFR-210 for implemented commands |
| Security base | NFR-100, NFR-110, NFR-120, NFR-130, NFR-140, NFR-150 |
| Robustness | NFR-70, NFR-80. Planned fuzz job runs. |
| Themes | CFG-10, CFG-20 |

## M2: Navigation, tabs, and view modes

| Work item | Exit criterion |
|---|---|
| View modes | VIW-160--210 |
| Navigation, links, history, outline | VIW-220--300 |
| Text selection and search | VIW-310--330 |
| Open variants, recents, view state | VIW-20, VIW-40, VIW-50, VIW-340, VIW-350 |
| Platform and release | PLT-10--60, PLT-130, NFR-10, NFR-50, NFR-60, NFR-160 |
| Language | CFG-50, CFG-60, CFG-90 |
| Tabs, tab groups, detach, session restore | TAB-10--210 |
| SyncTeX spike: parser choice ([technology-choices.md](technology-choices.md#synctex)) | Choice recorded. `synctex/` fixture passes forward and inverse queries. |
| SyncTeX forward and inverse search | SYN-10--130 |
| Print spike: one native print per OS ([architecture.md](architecture.md#15-print)) | Each OS shows the native dialog and prints `multipage.pdf`, or the fallback decision is recorded |

## M3: Annotations and save

| Work item | Exit criterion |
|---|---|
| Annotation model, overlay, tools | ANN-10--130 |
| Appearance streams, foreign annotations | ANN-150--180 |
| ISO 32000 conformance and `conformance` CI job ([testing.md](testing.md#annotation-conformance)) | ANN-200--270, NFR-240, NFR-250 |
| Undo and redo | ANN-190 |
| Incremental save, atomic write, close guard | PLT-70--120, NFR-90, SIG-130 |
| Byte-range-aware incremental save, `SignatureField`, port `SignatureProvider` without implementation ([architecture.md](architecture.md#17-signature-extension-point)) | Unit test: earlier revision bytes stay unchanged. `signed.pdf` still validates. |
| Print with annotations, selected pages | VIW-360--380 |
| Tab and print commands in the registry | CFG-125 |
| Annotation export | ANN-140 (COULD, may move) |

## M4: Forms and drawing

| Work item | Exit criterion |
|---|---|
| Form filling | FRM-10--60. Spike result on the pdfium form wrapper recorded. |
| AcroForm conformance | FRM-190, FRM-200. Conformance matrix covers `acroform.pdf`. VIW-370 passes with edited form values. |
| Free text, shapes, ink | FRM-90--170 |
| Undo and redo | FRM-180 |
| Form reset and flatten | FRM-70, FRM-80 (COULD, may move) |

## M5: Page operations and signature images

| Work item | Exit criterion |
|---|---|
| Page operations | PGE-10--140 |
| Signature images | SIG-10--120 |

## M6: Redaction and OCR

| Work item | Exit criterion |
|---|---|
| Redaction marks and review | PGE-200--240 |
| Apply redaction | PGE-250--310. Raw byte search finds no secret in the output of pages built in the tests. |
| OCR | OCR-10--100. Accuracy measured on `scanned-en-de.pdf`. |

## M7: Metadata and PDF/A

| Work item | Exit criterion |
|---|---|
| Metadata | MET-10--70 |
| PDF/A check and conversion | PDA-10--70. veraPDF passes on every converted fixture, checked by hand with `scripts/verapdf-check.sh`. |

## M8: Customization and 1.0

| Work item | Exit criterion |
|---|---|
| Toolbar, menu, shortcuts, profiles | CFG-100--180 |
| Dark page rendering | CFG-30 |
| Accessibility | NFR-220, NFR-230 |
| Window state | PLT-140 (COULD) |
| OS code signing and notarization | Signed installers on macOS and Windows (see [ASSUMPTIONS.md](../../ASSUMPTIONS.md)) |
| Shared UI package | Extraction decision made ([shared-ui.md](shared-ui.md)) |
| Trace | Planned `trace` job passes with zero missing MUST tags (NFR-190) |

## After 1.0

| Work item | Exit criterion |
|---|---|
| PAdES signing crate on the `SignatureProvider` port | SIG-140 (COULD). Not planned for a release. |

## Rules

1. Implement only requirements of the current milestone. Earlier COULD items may move to a later milestone.
2. A failed spike changes the plan before the milestone continues. Record the result in [ASSUMPTIONS.md](../../ASSUMPTIONS.md).
3. Add the `impl` and test tags in the same commit as the code.
