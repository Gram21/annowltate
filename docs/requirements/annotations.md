# Requirements: Annotations

Markup on text, comments, and sticky notes.
All saved annotations are standard ISO 32000 annotations, so other viewers show and edit them.
The SVG overlay during editing is UI only. The saved result never depends on the overlay.
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Markup

### REQ-ANN-10: Highlight selected text
- **Description:** When the user selects text with the pointer while the highlight tool is active, or runs `highlight` on a text selection, the application shall create a highlight annotation that covers the selected text.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: Page test `REQ-ANN-10 a markup tool applies the selection on release and draws no box`, and store test `REQ-ANN-30 a selection over two pages sends one markup request per page`. Gap: the pointer path ran with mocked IPC, not in the app. The keyboard path (REQ-NFR-210) still marks a box and snaps it to text.

### REQ-ANN-11: Comment on marked text
- **Description:** When the user clicks marked text while a markup tool is active, the application shall show a comment field at the mark and save the entered text as the contents of the markup annotation. If the setting "comment after marking" is on, the application shall show the same field right after the user marks text. The setting shall be on by default.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. Tests: store tests `REQ-ANN-11 ...` and `profiles.test.ts`. Gap: the field ran only against mocked IPC, not in the app.

### REQ-ANN-20: Underline and strikeout
- **Description:** When the user selects text with the pointer while the underline or strikeout tool is active, or runs `underline` or `strikeout` on a text selection, the application shall create the matching markup annotation.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Test: store test `REQ-ANN-20 underline and strikeout selections send their own markup kind`. Gap: no test checks the saved annotation kind on `multipage.pdf`. The keyboard path (REQ-NFR-210) still marks a box and snaps it to text.

### REQ-ANN-30: Markup across lines and pages
- **Description:** When a text selection spans several lines, the application shall cover each line with its own area, and when it spans several pages, the application shall create one annotation per page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: `textsel.test.ts` `REQ-ANN-30 a selection over three pages gives a tail, a full middle and a head range`, store test `REQ-ANN-30 a selection over two pages sends one markup request per page`, and pdf `text_span_gives_lines_and_char_count` for the line rects. Gap: no test checks the saved quads of a multi-line selection on `multipage.pdf`. The pointer handler did not run in a real app.

## Colors

### REQ-ANN-40: Color palette
- **Description:** The application shall offer a palette of at least six markup colors and use yellow as the default.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-ANN-45: Style options per tool
- **Description:** While a tool is active, the application shall show inline only the style options that the tool applies, and shall offer all of them in a style dialog.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-ANN-50: Change color
- **Description:** When the user picks a color for a selected annotation, the application shall change the color of that annotation.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `annotated-foreign.pdf`.

### REQ-ANN-60: Custom color
- **Description:** The application shall let the user add a color by RGB value to the palette.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-ANN-65: Width and opacity presets
- **Description:** The application shall offer preset stroke widths and preset opacities inline, and exact values in the style dialog.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

## Comments and notes

### REQ-ANN-70: Comment on markup
- **Description:** When the user adds or edits the comment of a markup annotation, the application shall store the text as the comment of that annotation.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-ANN-80: Create sticky note
- **Description:** When the user runs `note` and clicks on a page, the application shall create a sticky note at that point and open its comment for editing.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit and component test. `multipage.pdf`.

### REQ-ANN-85: Edit sticky note text
- **Description:** While the select tool is active, when the user clicks a sticky note, the application shall open its text for editing and store the changed text as the note contents.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Component test. `multipage.pdf`.

### REQ-ANN-90: Move sticky note
- **Description:** While the select tool is active, when the user drags a sticky note, the application shall move the note by the drag distance and keep it on the same page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-ANN-95: Resize sticky note
- **Description:** While the select tool is active, when the user drags the corner grip of a sticky note, the application shall resize the note by the drag distance.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Component test. `multipage.pdf`.

### REQ-ANN-100: Delete annotation
- **Description:** When the user deletes a selected annotation, the application shall remove the annotation and its popup.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `annotated-foreign.pdf`.

### REQ-ANN-110: Author and dates
- **Description:** When the application creates or changes an annotation, the application shall write the author name from the settings and the creation or modification date.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Tests: `new_annotation_carries_author_and_creation_date`, `changing_an_annotation_refreshes_its_modification_date`, and the settings dialog test.

## Annotation list

### REQ-ANN-120: Annotation list
- **Description:** The application shall list all annotations of the document with page, type, color, covered text, and comment.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `annotated-foreign.pdf`.

### REQ-ANN-130: Jump to annotation
- **Description:** When the user selects an entry in the annotation list, the application shall show and select that annotation on its page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `annotated-foreign.pdf`.

### REQ-ANN-140: Export annotations as text
- **Description:** When the user runs `annot.exportMarkdown`, the application shall write a Markdown file with page, covered text, and comment of each annotation.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. `annotated-foreign.pdf`. Gap: unit tests cover the Markdown builder and the command with a mocked save. The native save dialog and `annotated-foreign.pdf` did not run. The file name is fixed to `annotations.md`.

## Interoperability

### REQ-ANN-150: Standard annotation objects
- **Description:** The application shall save each annotation as an ISO 32000 annotation of the matching subtype with an appearance stream.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit tests `written_shapes_have_standard_keys_and_appearance` and `written_markups_have_standard_keys_quads_and_appearance` parse each written kind with lopdf and check that `/AP /N` is a stream with `/BBox`. External: `qpdf --check` passes on the `annotate-*` outputs of `crates/pdf/tests/conformance_outputs.rs`, run by `scripts/conformance/run.sh`. Gap: pdf.js did not render the outputs.

### REQ-ANN-160: Show foreign annotations
- **Description:** The application shall show annotations that other tools created, including subtypes that the application cannot edit.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. Synthetic foreign annotations on `multipage.pdf`.

### REQ-ANN-170: Edit foreign annotations
- **Description:** The application shall let the user change color, comment, and position of foreign annotations of the subtypes `Highlight`, `Underline`, `StrikeOut`, `Text`, `FreeText`, `Square`, and `Circle`.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `annotated-foreign.pdf`.

### REQ-ANN-180: Preserve unsupported annotations
- **Description:** When the application saves a document, the application shall keep the dictionary entries and streams of every annotation that the user did not change byte for byte, including subtypes and keys that the application does not know.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `annotated-foreign.pdf`. Tests `unchanged_foreign_annotations_keep_their_dictionaries_on_save` and `foreign_annotations_survive_an_engine_save` compare parsed dictionaries of unchanged annotations. Gap: the test does not compare raw bytes. `annotated-acrobat.pdf` is generated, not written by Acrobat.

### REQ-ANN-190: Undo and redo
- **Description:** When the user runs `undo` or `redo`, the application shall revert or repeat the last annotation edit.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

## ISO 32000 conformance

These rules apply to every annotation that the application writes.
They also apply to the form fields in [forms and drawing](forms-and-drawing.md) and the stamps in [signatures](signatures.md).
The test plan is in [testing](../plan/testing.md#annotation-conformance).

### REQ-ANN-200: Standard annotation dictionary
- **Description:** When the application writes an annotation, the application shall write a dictionary that conforms to ISO 32000-1 (PDF 1.7) and ISO 32000-2 (PDF 2.0) with `/Type /Annot`, the matching `/Subtype`, `/Rect`, `/C`, `/CA`, `/Contents`, `/T`, `/NM`, `/M`, and `/F`.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit tests `written_shapes_have_standard_keys_and_appearance` and `written_markups_have_standard_keys_quads_and_appearance` check these keys on every written kind. Tests `highlight_written_by_the_engine_has_contents_and_appearance` and `highlight_without_author_is_titled_anonymous` check them on an engine highlight. External: `qpdf --check` passes on the `annotate-*` outputs. veraPDF checks PDF/A files only, so it does not check annotations. The `/T` value is `Anonymous` when the author setting is empty.

### REQ-ANN-210: QuadPoints for text markup
- **Description:** When the application writes a `Highlight`, `Underline`, `StrikeOut`, or `Squiggly` annotation, the application shall write `/QuadPoints` with one quadrilateral per covered line in the order that ISO 32000 specifies.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf` (test `markup_over_two_lines_writes_two_quads` checks the ISO point order). `mixed-pages.pdf` (test `markup_on_mixed_pages_stays_inside_each_page` checks each page box, including `/Rotate 90`).

### REQ-ANN-220: Appearance stream for every annotation
- **Description:** When the application writes or changes an annotation, the application shall write a normal appearance stream `/AP /N` that shows the annotation without the annotation dictionary.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Test `every_written_shape_has_the_standard_dictionary` checks that shapes have `/AP /N`. Test `highlight_written_by_the_engine_has_contents_and_appearance` checks the `/AP /N` of an engine highlight, and `two_line_highlight_box_covers_both_lines` checks that its box covers every line. Gap: a manual `pdftoppm` render of a saved two-line highlight drew both lines. mutool and pdf.js did not run. No automated render compare exists.

### REQ-ANN-230: Popup for notes
- **Description:** When the application writes a sticky note or a markup annotation with a comment, the application shall write a `Popup` annotation and link it with `/Popup` and `/Parent`.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: `note_is_written_with_linked_popup`, `comment_on_markup_adds_exactly_one_popup`, `popup_stays_hidden_from_list_and_dies_with_its_note`.

### REQ-ANN-240: Replies with IRT
- **Description:** When the user replies to a comment, the application shall write the reply as a `Text` annotation with `/IRT` set to the parent annotation and `/RT /R`.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf` (test `reply_points_at_its_parent_with_reply_type`). Gap: unit tests, a store test, and a reply form test exist. The round trip through pdf.js did not run. `annotated-acrobat.pdf` is generated, not written by Acrobat.

### REQ-ANN-250: No sidecar storage
- **Description:** The application shall store all annotations inside the PDF file and shall not need a sidecar file or a private database to show them.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. Test `saved_annotations_live_inside_the_pdf_alone` saves into an empty folder, asserts that the folder holds only the saved PDF, and lists every annotation of a copy reopened elsewhere. Manual `pdftoppm` runs rendered a saved square and a saved two-line highlight. Gap: the write path with `atomic_write` (temp file and rename) is not part of that test. Its cleanup is tested in `annowltate-watch` (REQ-PLT-90).

### REQ-ANN-260: Read annotations from other tools
- **Description:** The application shall show and list the annotations that Adobe Acrobat, Apple Preview, Okular, Foxit, and Zotero write, including replies and popups.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Golden. `annotated-acrobat.pdf`, `annotated-preview.pdf`, `annotated-okular.pdf`, `annotated-foxit.pdf`, `annotated-zotero.pdf`. Interim unit test `annotations_written_by_other_readers_are_listed` checks the kind and comment of each listed annotation. Gap: the five files imitate each tool's dictionaries. No reader wrote them. The golden compare did not run. Added evidence: `mupdf-annotated.pdf` and `latex-annotated.pdf` (see `fixtures/README.md`), read by `annotations_written_by_mupdf_and_pdftex_are_listed`. Neither file comes from one of the five named tools.

### REQ-ANN-270: Overlay is UI only
- **Description:** When the application saves a document, the application shall write the result as standard annotations and shall not write any state that only the editing overlay can read.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. Render of each saved shape in a fresh pdfium without the overlay. `multipage.pdf`.
