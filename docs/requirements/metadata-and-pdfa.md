# Requirements: Metadata and PDF/A

Show and edit document metadata. Check and convert documents to PDF/A.
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Metadata

### REQ-MET-10: Show metadata
- **Description:** When the user runs `metadata`, the application shall show title, author, subject, keywords, creator, producer, creation date, and modification date.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-MET-20: Show document properties
- **Description:** When the user runs `metadata`, the application shall show PDF version, page count, size of the first page, file size, encryption state, tagged state, and claimed PDF/A level.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `metadata.pdf`, `encrypted.pdf`, `pdfa-candidate-embedded.pdf`.
- **Gap:** The dialog shows all seven values. Tests cover page count, size, encryption, tagged state, and claimed PDF/A level on `metadata.pdf`. The claimed level comes from XMP text and is not validated.

### REQ-MET-30: Info and XMP differ
- **Description:** If the document information dictionary and the XMP metadata have different values for a field, then the application shall show both values.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `metadata.pdf`.
- **Gap:** Only Title, Author, Subject, and Keywords are compared. A field with no XMP value is not compared. XML entities other than the five standard ones are not decoded.

### REQ-MET-40: Edit metadata
- **Description:** The application shall let the user edit title, author, subject, and keywords.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `metadata.pdf`.

### REQ-MET-50: Write Info and XMP together
- **Description:** When the application saves edited metadata, the application shall write the same values to the document information dictionary and to the XMP metadata.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `metadata.pdf`. Test `set_metadata_writes_info_and_xmp_together` checks the written packet and that `properties` reports no conflict. Gap: a document without an XMP packet gets none. XMP properties written as attributes are not updated. Other language alternatives of `dc:title` and `dc:description` are replaced by the `x-default` value.

### REQ-MET-60: Dates on save
- **Description:** When the application saves a document, the application shall set the modification date and keep the creation date.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-MET-70: Show raw XMP
- **Description:** When the user runs `doc.showXmp`, the application shall show the XMP packet as read-only text.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. `metadata.pdf`. Test `xmp_packet_returns_raw_packet_or_empty_without_metadata` (Rust). Test file `Xmp.test.tsx` (vitest) checks the command, the read-only text, and closing. Manual check: run `doc.showXmp` on `metadata.pdf`.

## PDF/A

### REQ-PDA-10: Check PDF/A readiness
- **Description:** When the user runs `pdfaCheck`, the application shall list each item that prevents conversion to PDF/A-2b with page number where it applies.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `pdfa-candidate-unembedded.pdf`.

### REQ-PDA-20: Convert to PDF/A-2b
- **Description:** When the user runs `pdfaConvert` on a document whose fonts are all embedded, the application shall write a new file that conforms to PDF/A-2b.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** External with veraPDF. `pdfa-candidate-embedded.pdf`.

### REQ-PDA-30: Convert to PDF/A-2u
- **Description:** Where every font in the document has a Unicode mapping, the application shall offer conversion to PDF/A-2u.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** External with veraPDF. `pdfa-candidate-2u.pdf` comes from `pdfa-candidate-embedded.pdf` with a `ToUnicode` map added in memory by `crates/pdf/tests/conformance_outputs.rs`. The `conformance` job runs veraPDF on it.

### REQ-PDA-40: No false claims
- **Description:** If the application cannot remove a blocking item, then the application shall not write a file and shall list the blocking items.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `pdfa-candidate-unembedded.pdf`.

### REQ-PDA-50: Remove forbidden content
- **Description:** When the application converts a document, the application shall remove JavaScript, launch actions, additional actions (`AA`), other forbidden actions, and encryption and report each removal. The application shall also set the annotation flags to print and clear the invisible, hidden, no-view, and locked-contents flags. The application shall remove the rollover and down appearance states, remove `NeedAppearances`, and set `Interpolate` to false. The application shall delete hidden annotations and not make them visible. The application shall report each of these changes.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** External with veraPDF. `pdfa-javascript-2b.pdf` comes from `javascript-launch.pdf` in `crates/pdf/tests/conformance_outputs.rs`. The `conformance` job runs veraPDF on it.

### REQ-PDA-60: New file
- **Description:** When the application converts a document, the application shall write the result to a new file and keep the source file unchanged.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `pdfa-candidate-embedded.pdf`.

### REQ-PDA-70: External converter
- **Description:** Where Ghostscript is installed on the device, the application shall offer Ghostscript as converter for documents that the built-in converter rejects.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** External with veraPDF. `pdfa-candidate-unembedded.pdf`.
