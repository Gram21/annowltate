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
- **Verification:** Benchmark. No fixture.

### REQ-NFR-20: First page
- **Description:** When the user opens a document, the application shall show the first page within 500 ms.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `text-multipage.pdf`, `large-1000p.pdf`.

### REQ-NFR-30: Sharp page after scroll
- **Description:** When scrolling stops, the application shall show visible pages at full resolution within 150 ms.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `large-1000p.pdf`.

### REQ-NFR-40: Reload time
- **Description:** When a live reload starts, the application shall show the reloaded current page within 300 ms for a document of 100 pages.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `latex/` rebuild script.

### REQ-NFR-50: Memory
- **Description:** While one window shows `large-1000p.pdf`, the application shall use less than 400 MB resident memory.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Benchmark. `large-1000p.pdf`.

### REQ-NFR-60: Installer size
- **Description:** Each installer shall be smaller than 45 MB including English and German OCR data.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Inspection by the `tauri-build` CI job.

## Reliability

### REQ-NFR-70: No change without save
- **Description:** The application shall not write to a source file unless the user runs a save command.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration with a file hash before and after a session. `text-multipage.pdf`.

### REQ-NFR-80: Malformed input
- **Description:** If a document is malformed, then the application shall report an error and shall not terminate.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration with the malformed corpus and a fuzz run. `broken-xref.pdf`.

### REQ-NFR-90: Valid output
- **Description:** Every file that the application writes shall pass `qpdf --check` without errors.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** External with qpdf on every saved test output.

## Security

### REQ-NFR-100: No document JavaScript
- **Description:** The application shall not execute JavaScript from a document.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration. `javascript-launch.pdf`.

### REQ-NFR-110: No launch actions
- **Description:** The application shall not run launch actions and shall not open embedded files without a user command.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration. `javascript-launch.pdf`.

### REQ-NFR-120: Session-authorized paths
- **Description:** The application core shall read or write only paths that the user selected in this session by dialog, drop, command-line argument, or recent-files entry.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit. No fixture.

### REQ-NFR-130: Content security policy
- **Description:** The user interface shall run under a content security policy that blocks inline scripts, `eval`, and remote origins.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit on `tauri.conf.json`. E2E probe that a blocked request fails.

### REQ-NFR-140: Network use
- **Description:** The application shall make network requests only for the update check and for links that the user activates.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Inspection of capabilities and CSP `connect-src`.

### REQ-NFR-150: No telemetry
- **Description:** The application shall not collect or send usage data.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Inspection.

### REQ-NFR-160: Signed and attested releases
- **Description:** Each release shall include SHA-256 checksums, SBOMs, a build provenance attestation, and updater signatures for all installers.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Inspection by the `checksums` release job.

## Maintainability

### REQ-NFR-170: Architecture rules
- **Description:** If code breaks a dependency rule of the architecture, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit on a seeded violation in `scripts/arch` tests.

### REQ-NFR-180: Current C4 diagram
- **Description:** If the committed C4 diagram differs from the diagram generated from the code, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit on a seeded difference in `scripts/arch` tests.

### REQ-NFR-190: Traceability
- **Description:** If a `MUST` requirement has no implementation tag or a required test tag, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Inspection of the `trace` CI job output.

### REQ-NFR-200: License compatibility
- **Description:** If a shipped dependency has a license outside the GPL-3.0-only allow list, then CI shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Inspection of `deny.toml` and the npm license check.

## Accessibility

### REQ-NFR-210: Keyboard operation
- **Description:** The application shall make every command available by keyboard.
- **Type:** Non-functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Unit on the command registry. E2E for focus order.

### REQ-NFR-220: Contrast
- **Description:** The application shall meet WCAG 2.2 level AA contrast for text and controls in both themes.
- **Type:** Non-functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Unit on theme tokens. Manual spot check.

### REQ-NFR-230: Accessible names
- **Description:** The application shall give every control an accessible name in the active language.
- **Type:** Non-functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** E2E with an accessibility tree query.

## Compatibility

### REQ-NFR-240: Interoperable output
- **Description:** The application shall write annotations and form values only as ISO 32000 objects that pdfium, MuPDF, pdf.js, and poppler show the same as the application.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** External round-trip matrix in the `conformance` CI job ([testing](../plan/testing.md#annotation-conformance)). `text-multipage.pdf`, `acroform.pdf`.

### REQ-NFR-250: Acrobat compatibility check
- **Description:** Before each release, the application shall pass the Acrobat compatibility checklist in [testing](../plan/testing.md#acrobat-checklist).
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Manual with Adobe Acrobat Reader. `text-multipage.pdf`, `acroform.pdf`.
