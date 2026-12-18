# Requirements: Page Operations and Redaction

Reorder, delete, insert, merge, split, extract, rotate, and redact.
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Page operations

### REQ-PGE-10: Select pages
- **Description:** The application shall let the user select several pages in grid mode and in the thumbnail panel with Ctrl or Cmd click and Shift click.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-PGE-20: Reorder by drag and drop
- **Description:** When the user drags selected pages to a new position in grid mode, the application shall move the pages to that position.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`, `outline.pdf`.

### REQ-PGE-30: Move by command
- **Description:** When the user runs `movePageTo` with a target position, the application shall move the selected pages to that position.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-40: Delete pages
- **Description:** When the user runs `deletePage`, the application shall remove the selected pages.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`, `outline.pdf`.

### REQ-PGE-50: Insert blank page
- **Description:** When the user runs `insertBlank`, the application shall insert an empty page with the size of the adjacent page before or after the current page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`, `outline.pdf`.

### REQ-PGE-60: Insert from another PDF
- **Description:** When the user runs `insertPages` and selects a PDF and a page range, the application shall insert those pages at the chosen position.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`, `outline.pdf`.

### REQ-PGE-70: Merge files
- **Description:** When the user runs `mergeFiles` with an ordered list of PDF files, the application shall create a new document with all pages in that order.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`, `acroform.pdf`.

### REQ-PGE-80: Split by ranges
- **Description:** When the user runs `splitDoc` with page ranges, the application shall write one file per range.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-PGE-90: Split every N pages
- **Description:** When the user runs `splitEvery` with a page count N, the application shall write one file for each block of N pages.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-100: Extract pages
- **Description:** When the user runs `extractPages`, the application shall write the selected pages to a new file and keep the current document unchanged.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-PGE-110: Rotate pages
- **Description:** When the user runs `rotateCcw` or `rotateCw`, the application shall rotate the selected pages by 90 degrees.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Golden. `multipage.pdf`.

### REQ-PGE-120: Keep page content intact
- **Description:** When the application moves, inserts, merges, splits, or extracts pages, the application shall keep the annotations and form fields of each page.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `annotated-foreign.pdf`, `acroform.pdf`.

### REQ-PGE-130: Dangling links and outline entries
- **Description:** When the application removes a page, the application shall remove links and outline entries that point to that page.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`, `outline.pdf`.

### REQ-PGE-140: Undo and redo
- **Description:** When the user runs `undo` or `redo`, the application shall revert or repeat the last unsaved page operation.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

## Redaction

### REQ-PGE-200: Mark area
- **Description:** When the user runs the `redact` command and drags a box on a page, the application shall create a redaction mark for that area. If a mark with the same page and area exists, the application shall not add a second one.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-210: Mark text
- **Description:** When the user runs `redact.markText` and drags over text on a page, the application shall create a redaction mark for each line of text in that area.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-220: Mark search matches
- **Description:** When the user runs `redact.markMatches` after a search, the application shall create a redaction mark for every match in the document. Repeated runs shall not add duplicate marks. If no search results exist, the application shall open the search bar.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-230: Review marks
- **Description:** While redaction marks exist, the application shall show them as outlines and in a list by page. The application shall let the user delete single marks or all marks. Marks stay in the application and are not written to the file until the user applies them. When the user deletes, moves or inserts pages, the application shall move each mark with its page and drop the marks of deleted or rotated pages. When the user runs undo or redo, or reloads the file from disk, the application shall drop all marks of that document. When the user closes the document, the application shall drop its marks.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-240: Confirm before applying
- **Description:** When the user runs `redact.apply`, the application shall warn that the removal is permanent and that the original file stays unchanged. After the user confirms, the application shall apply the redaction to all marked pages in one step and ask for a target file with a new file name as default. If the redaction fails, the application shall leave the document unchanged, keep the marks and show the error. The redaction shall be one undo step.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-PGE-250: Remove text under marks
- **Description:** When the application applies redaction, the application shall remove every glyph whose bounds intersect a redaction mark from the page content.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with text extraction and a raw byte search of the decompressed file. Pages built in the test.

### REQ-PGE-260: Remove graphics under marks
- **Description:** When the application applies redaction, the application shall remove vector paths that intersect a redaction mark and set image pixels inside the mark to the fill color.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. Pages built in the test.

### REQ-PGE-270: Remove annotations and fields under marks
- **Description:** When the application applies redaction, the application shall remove annotations and form fields that intersect a redaction mark.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. Pages built in the test.

### REQ-PGE-280: Fill marked areas
- **Description:** When the application applies redaction, the application shall paint each redaction mark with the fill color, black by default.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `crates/pdf/src/redact.rs` (`exact_removal_paints_marks_with_the_fill_color`, `fill_pixel_follows_the_image_color_space`), `src/model/profiles.test.ts` (default, persisted value) and `src/state/store.redact.test.ts` (fill sent with the redaction). Gap: no unit test for the color input in the redaction bar.

### REQ-PGE-290: No earlier revisions
- **Description:** When the application applies redaction, the application shall write the result as a full rewrite without earlier revisions and without unreferenced objects.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with a raw byte search. Pages built in the test, with an incremental update.

### REQ-PGE-300: Sanitize option
- **Description:** When the application applies redaction, the application shall also remove document metadata, embedded files, and JavaScript. The option `redact.sanitize` is selected by default. If the user clears it, the application shall keep these items.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. Pages built in the test.

### REQ-PGE-310: Raster fallback
- **Description:** If the application cannot remove content under a mark exactly, then the application shall replace that page with a raster image of the redacted page and report the page number.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. Pages built in the test.
