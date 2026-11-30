# Requirements: Non-functional

Performance, reliability, security, maintainability, accessibility, and privacy.
Benchmarks run on the reference machine ([testing.md](../plan/testing.md#benchmarks)).
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Performance

### REQ-NFR-10: Cold start
- **Description:** The application shall show its first window within 1.5 s after start.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. No fixture. Gap: needs a timed start on the reference machine. No harness exists.

### REQ-NFR-20: First page
- **Description:** When the user opens a document, the application shall show the first page within 500 ms.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `multipage.pdf`, `large-1000p.pdf`. Gap: needs a timed run on the reference machine with a real window. No harness exists.

### REQ-NFR-30: Sharp page after scroll
- **Description:** When scrolling stops, the application shall show visible pages at full resolution within 150 ms.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `large-1000p.pdf`. Gap: needs a timed render on the reference machine. No harness exists.

### REQ-NFR-40: Reload time
- **Description:** When a live reload starts, the application shall show the reloaded current page within 300 ms for a document of 100 pages.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `latex/` rebuild script. Gap: needs a timed reload on the reference machine. The `latex/` rebuild script named here does not exist in the repo; the `latex/` directory is absent. No harness exists.

### REQ-NFR-50: Memory
- **Description:** While one window shows `large-1000p.pdf`, the application shall use less than 400 MB resident memory.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `large-1000p.pdf`. Gap: needs resident memory measured on the reference machine. `large-1000p.pdf` is not in `fixtures/`.

### REQ-NFR-60: Installer size
- **Description:** Each installer shall be smaller than 45 MB including English and German OCR data.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Inspection by the `tauri-build` CI job. Gap: needs a built installer with OCR data. The `tauri-build` CI job has no size check.

## Reliability

### REQ-NFR-70: No change without save
- **Description:** The application shall not write to a source file unless the user runs a save command.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `source_changes_only_on_explicit_save` (`src-tauri/src/main.rs`) compares the source bytes after an edit, after `saved_bytes`, and after the explicit write. `multipage.pdf`.

### REQ-NFR-80: Malformed input
- **Description:** If a document is malformed, then the application shall report an error and shall not terminate.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with truncated and corrupted copies. `multipage.pdf`.

### REQ-NFR-90: Valid output
- **Description:** Every file that the application writes shall pass `qpdf --check` without errors.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** External with qpdf on every saved test output. `conformance` job runs `scripts/conformance/run.sh`. Gap: the job has not run in CI, and qpdf, mutool, and veraPDF were not run locally.

## Security

### REQ-NFR-100: No document JavaScript
- **Description:** The application shall not execute JavaScript from a document.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `javascript-launch.pdf` (`opens_document_with_javascript_and_launch_actions`). Unit: `scripts/ci/nfr.test.mjs` checks that the pinned pdfium build is not the V8 build.

### REQ-NFR-110: No launch actions
- **Description:** The application shall not run launch actions and shall not open embedded files without a user command.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `javascript-launch.pdf` (`opens_document_with_javascript_and_launch_actions`). The link model has URI and page targets only. No code opens embedded files.

### REQ-NFR-120: Session-authorized paths
- **Description:** The application core shall read or write only paths that the user selected in this session by dialog, drop, command-line argument, or recent-files entry.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit: `only_picked_or_recent_paths_are_authorized` (`src-tauri/src/main.rs`). No fixture. Open (`open_doc`) and save (`write_file`) check the set. Saved session tabs also count as authorized, which the description does not list. Gap: SyncTeX companion files and app-owned files (settings, session, pdfium, OCR data) are read without a check. Writes of new files (merge, extract, split, PDF/A) are not checked. Capabilities grant no `fs` permission (tested in `scripts/ci/security.test.mjs`).

### REQ-NFR-130: Content security policy
- **Description:** The user interface shall run under a content security policy that blocks inline scripts, `eval`, and remote origins.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on `tauri.conf.json`. E2E probe that a blocked request fails. Gap: the unit test on `tauri.conf.json` exists in `scripts/ci/security.test.mjs`. The E2E probe that a blocked request fails is missing.

### REQ-NFR-140: Network use
- **Description:** The application shall make network requests only for the update check and for links that the user activates.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `scripts/ci/security.test.mjs` (CSP `connect-src`, capabilities) and `scripts/ci/nfr.test.mjs` (no network call in web sources, no HTTP client crate). No update check exists yet ([REQ-PLT-50](platform.md)).

### REQ-NFR-150: No telemetry
- **Description:** The application shall not collect or send usage data.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `scripts/ci/security.test.mjs` and `scripts/ci/nfr.test.mjs` (no telemetry package, no telemetry crate, no network call in web sources).

### REQ-NFR-160: Signed and attested releases
- **Description:** Each release shall include SHA-256 checksums, SBOMs, a build provenance attestation, and updater signatures for all installers.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Inspection by the `checksums` release job. Gap: `scripts/ci/nfr.test.mjs` checks checksums, SBOMs, and attestation in `release.yml`. The Tauri updater and its signatures are not configured.

## Maintainability

### REQ-NFR-170: Architecture rules
- **Description:** If code breaks a dependency rule of the architecture, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on a seeded violation in `scripts/arch/c4.test.mjs`. The `arch` CI job runs `scripts/ci/arch.sh`.

### REQ-NFR-180: Current architecture diagram
- **Description:** If the committed architecture diagram differs from the diagram generated from the code, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on a seeded difference in `scripts/arch/c4.test.mjs`. The `arch` CI job fails on `git diff --exit-code -- docs/architecture`.

### REQ-NFR-190: Traceability
- **Description:** If a `MUST` requirement has no implementation tag or a required test tag, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit test `REQ-NFR-190` in `scripts/ci/nfr.test.mjs`, run by `npm test` in the `web` job and by `make ci`. It checks that each Implemented MUST requirement is cited in source or tests. Gap: the test checks any citation, not impl and test separately. A probe over `src`, `crates`, `src-tauri`, and `scripts` finds 103 Implemented MUST requirements without an impl citation, a test citation, or both (e.g. `REQ-ANN-50` has no test tag, `REQ-NFR-140` has no impl tag). Enforcing the split fails CI. No OpenFastTrace `trace` job exists in `ci.yml`.

### REQ-NFR-200: License compatibility
- **Description:** If a shipped dependency has a license outside the GPL-3.0-only allow list, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `scripts/ci/nfr.test.mjs` checks npm licenses from `package-lock.json`. Unit: `scripts/notices/notices.test.mjs` checks that each bundled native component has a licence id, a source URL and licence text. The `audit` CI job runs `cargo deny check` with `deny.toml`. Gap: PDFium's bundled third-party code (libjpeg-turbo, libopenjpeg, libpng, zlib, freetype, and others) has no separate notice entry.

## Accessibility

### REQ-NFR-210: Keyboard operation
- **Description:** The application shall make every command available by keyboard.
- **Type:** Non-functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the command registry: each command has a working shortcut or a menu, toolbar, or ribbon control, and no control has a positive tab index (`src/ui/a11y.test.tsx`). Unit on the keyboard placement geometry (`src/model/keyboard.test.ts`). Key-event tests for rectangle, ellipse, ink, note, sign placement, move, resize, and delete (`src/ui/Page.test.tsx`). Gap: no E2E test of focus order. Gap: no key-event test for line, arrow, and eraser placement. Unit tests cover ribbon, tab menu, and dialog keys.

### REQ-NFR-220: Contrast
- **Description:** The application shall meet WCAG 2.2 level AA contrast for text and controls in both themes.
- **Type:** Non-functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on theme tokens. Manual spot check. Gap: `src/model/contrast.test.ts` covers the theme tokens. The manual spot check is open.

### REQ-NFR-230: Accessible names
- **Description:** The application shall give every control an accessible name in the active language.
- **Type:** Non-functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit test `REQ-NFR-230` in `src/ui/a11y.test.tsx` checks every control in the default window, open document windows (grid, outline, annotations, ribbon tabs, find bar), the menu bar and tab menu items, the sticky-note textarea, and the seven dialogs (Settings, group, metadata, PDF/A, signature, about, unlock) in en and de. Gap: no E2E accessibility tree query exists. The check tests for a non-empty name in the DOM, not the browser accessible-name algorithm.

## Compatibility

### REQ-NFR-240: Interoperable output
- **Description:** The application shall write annotations and form values only as ISO 32000 objects that pdfium, MuPDF, pdf.js, and poppler show the same as the application.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** External round-trip matrix in the `conformance` CI job ([testing](../plan/testing.md#annotation-conformance)). `multipage.pdf`, `acroform.pdf`. Gap: the `conformance` CI job runs `mutool info` and `pdftoppm` only. It has not run in CI. The pdfium and pdf.js round-trip matrix does not exist.

### REQ-NFR-250: Acrobat compatibility check
- **Description:** Before each release, the application shall pass the Acrobat compatibility checklist in [testing](../plan/testing.md#acrobat-checklist).
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Manual with Adobe Acrobat Reader. `multipage.pdf`, `acroform.pdf`. Gap: manual with Acrobat Reader before a release.
