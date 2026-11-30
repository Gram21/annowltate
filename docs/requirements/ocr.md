# Requirements: OCR

Text recognition for scanned pages. The result is an invisible text layer.
See the [index](index.md) for the glossary, fields, and fixtures.

---

### REQ-OCR-10: Run OCR
- **Description:** When the user runs `ocr` for the whole document or for selected pages, the application shall recognize the text on those pages.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-OCR-20: Invisible text layer
- **Description:** When OCR finishes for a page, the application shall add the recognized words as invisible text at their positions on the page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with text extraction. `multipage.pdf`.

### REQ-OCR-30: Unchanged appearance
- **Description:** When the application adds a text layer, the application shall not change the rendered appearance of the page.
- **Type:** Non-functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Golden with zero tolerance. `multipage.pdf`.

### REQ-OCR-40: English and German
- **Description:** The application shall recognize English and German text, and the user shall be able to select one or both languages.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `scanned-en-de.pdf`.

### REQ-OCR-50: Accuracy
- **Description:** The application shall recognize at least 95 % of the words of the ground truth text of the 300 dpi fixture.
- **Type:** Non-functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `scanned-en-de.pdf` with `scanned-en-de.txt`. Test `recognizes_at_least_95_percent_of_the_ground_truth_words` runs the bundled Tesseract and skips when it is absent.

### REQ-OCR-60: Skip pages with text
- **Description:** If a selected page already has extractable text, then the application shall skip the page unless the user checks the option "Also recognize pages that have text".
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-OCR-70: Progress and cancel
- **Description:** While OCR runs, the application shall show the progress per page and stop after the current page when the user cancels.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-OCR-80: Viewing stays responsive
- **Description:** While OCR runs, the application shall keep scrolling and zooming in all windows responsive.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Benchmark. `scanned-en-de.pdf` is recognized in English and German while `large-1000p.pdf` (generated) is scrolled and zoomed. Test `perf_viewing_during_ocr` in `crates/pdf/tests/perf.rs`. The threshold is 150 ms, taken from REQ-NFR-30 because this requirement names no number. Measured on Apple M3 Pro, macOS 26.7.3, no margin. Quiet host: median 1.4 ms, max 16.5 ms, n=17 during OCR; baseline median 1.3 ms. Under load: median 3.4 ms, max 40.2 ms, n=34. Gap: the test drives the engine and the bundled Tesseract, not the window. Only macOS was measured.

### REQ-OCR-90: Offline
- **Description:** The application shall run OCR without network access.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with the network blocked. `scanned-en-de.pdf`. Test `recognizes_with_the_network_denied` runs the bundled Tesseract under `sandbox-exec` with network access denied. The test also checks that the sandbox blocks a local HTTP request. Gap: the check runs on macOS only. Linux and Windows have no network-blocked check.

### REQ-OCR-100: More languages
- **Description:** Where the user adds a Tesseract language data file to the OCR data folder, the application shall offer that language.
- **Type:** Functional (ISO 25010: Maintainability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. Test `language_file_added_to_the_data_folder_is_offered` adds `fra.traineddata` to a temporary folder. Gap: no OCR run with the new language. `scanned-en-de.pdf` in `fixtures/` has English and German text only.
