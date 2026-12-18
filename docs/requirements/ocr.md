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
- **Verification:** Integration. `scanned-en-de.pdf` with `scanned-en-de.txt`. Test `recognizes_at_least_95_percent_of_the_ground_truth_words` runs the installed Tesseract from `ANNOWLTATE_OCR_DIR` and skips when that variable is not set.

### REQ-OCR-60: Skip pages with text
- **Description:** If a selected page already has extractable text, then the application shall skip the page unless the user checks the option "Also recognize pages that have text".
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-OCR-70: Progress and cancel
- **Description:** While OCR runs, the application shall show the progress per page and stop when the user cancels. If Tesseract runs longer than 300 s for one page, then the application shall kill the process and return `ocr.timeout`. When the user cancels, the application shall kill the Tesseract process and return `ocr.cancelled` for the running page. After a cancel, the application shall keep the text layers of the pages that it already recognized.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `kills_a_hanging_engine_on_timeout_and_cancel` and `stops_after_the_current_page_on_cancel` in `crates/ocr/src/lib.rs`. No fixture. Gap: no test uses the 300 s limit. The timeout test uses 100 ms.

### REQ-OCR-80: Viewing stays responsive
- **Description:** While OCR runs, the application shall keep scrolling and zooming in all windows responsive.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Benchmark. `scanned-en-de.pdf` is recognized in English and German while `large-1000p.pdf` (generated) is scrolled and zoomed. Test `perf_viewing_during_ocr` in `crates/pdf/tests/perf.rs` (needs `ANNOWLTATE_OCR_DIR`). The threshold is 150 ms, taken from REQ-NFR-30 because this requirement names no number. Measured on Apple M3 Pro, macOS 26.7.3, no margin. Quiet host: median 1.4 ms, max 16.5 ms, n=17 during OCR; baseline median 1.3 ms. Under load: median 3.4 ms, max 40.2 ms, n=34. Gap: the test drives the engine and the installed Tesseract, not the window. Only macOS was measured.

### REQ-OCR-90: Offline
- **Description:** The application shall run OCR without network access.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with the network blocked. `scanned-en-de.pdf`. Test `recognizes_with_the_network_denied` runs the installed Tesseract under `sandbox-exec` with network access denied. The test also checks that the sandbox blocks a local HTTP request. Gap: the check runs on macOS only. Linux and Windows have no network-blocked check.

### REQ-OCR-100: More languages
- **Description:** Where the user adds a Tesseract language data file to the OCR data folder, the application shall offer that language.
- **Type:** Functional (ISO 25010: Maintainability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. Test `language_file_added_to_the_data_folder_is_offered` adds `fra.traineddata` to a temporary folder. Gap: no OCR run with the new language. `scanned-en-de.pdf` in `fixtures/` has English and German text only.

### REQ-OCR-110: Install OCR components on demand
- **Description:** When the user asks, the application shall download the OCR engine and the selected language data. Before the download, the application shall show the total size.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `install_downloads_then_hands_the_checked_hash_to_the_store` in `crates/domain/src/components.rs`. UI: `shows the total download size before the download starts` in `src/ui/OcrComponents.test.tsx`. Store: `src/state/store.components.test.ts`. Gap: no automated test reaches the network. The HTTP adapter `Https` in `src-tauri/src/ocr_components.rs` was checked once by hand against a pinned language file. No Windows or Linux engine archive has been installed.

### REQ-OCR-120: Verified component install
- **Description:** The application shall download a component only over HTTPS from an allow-listed host. The application shall refuse a download that is larger than its pinned size. The application shall install a component only when its SHA-256 matches the pinned value. The application shall refuse an archive with a path outside the target folder, a link, or more than 256 MB of content.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `allows_only_https_on_listed_hosts`, `install_refuses_a_url_outside_the_allow_list_before_downloading` in `crates/domain/src/components.rs`. Unit: `language_is_written_only_when_its_hash_matches`, `archive_with_a_parent_path_is_refused_and_leaves_nothing`, `archive_with_a_symlink_is_refused`, `archive_that_expands_past_the_limit_is_refused` in `crates/watch/src/components.rs`. Unit: `redirects_stay_on_https_allow_listed_hosts_and_are_capped`, `download_stops_at_the_pinned_size` in `src-tauri/src/ocr_components.rs`. Unit: `scripts/ocr/make-manifest.test.mjs` checks the hashes written at release time. Gap: the release-time hash of each platform archive is checked by the release workflow only. The engine archive for Windows and Linux has not been built by this change.

### REQ-OCR-130: Remove an OCR component
- **Description:** When the user removes an installed component, the application shall delete the files of that component.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit: `remove_deletes_the_engine_and_one_language_and_ignores_missing_files` in `crates/watch/src/components.rs`. Unit: `remove_uses_the_manifest_kind_and_rejects_unknown_ids` in `crates/domain/src/components.rs`. UI: `removes an installed component through its own button` in `src/ui/OcrComponents.test.tsx`.

### REQ-OCR-140: Prompt for a missing component
- **Description:** If OCR starts while the engine or a selected language is missing, then the application shall open the OCR components dialog and state the reason.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `starting OCR without the engine opens the components dialog with the reason` in `src/state/store.components.test.ts`. UI: `shows the reason it opened as an alert` in `src/ui/OcrComponents.test.tsx`. Mapping: `src/model/ocrComponents.test.ts`. Gap: no test opens the dialog for a missing language. The button in the options banner has no test.

### REQ-OCR-150: Error codes for missing components
- **Description:** If the engine is missing, the application shall return `ocr.not_installed`. If a selected language is missing, the application shall return `ocr.language_missing`.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `missing_engine_fails_with_its_code` and `a_requested_language_that_is_not_installed_fails_with_its_code` in `crates/ocr/src/lib.rs`. Unit: `every_error_code_is_namespace_dot_snake_case` in `crates/domain/src/lib.rs`.
