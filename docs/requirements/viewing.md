# Requirements: Viewing, Navigation and Live Reload

Viewing is the main use case. A typical user reads a PDF that LaTeX rebuilds many times per hour.
Tabs and tab groups are in [tabs.md](tabs.md). SyncTeX is in [synctex.md](synctex.md).
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Open and render

### REQ-VIW-10: Open via native dialog
- **Description:** When the user runs the command `open`, the application shall show a native file dialog filtered to PDF files and open the selected file.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture. Test `open_dialog_filters_pdf_files` covers the PDF filter that `doc_open` passes to the dialog. Gap: no automated check drives the native dialog. Manual check: run `open`, confirm the PDF filter, open `multipage.pdf`.

### REQ-VIW-20: Open via drag and drop
- **Description:** When the user drops a PDF file on a window, the application shall open that file.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Test `only_pdf_files_are_opened_on_drop` covers the PDF filter of dropped paths. Gap: the drop event itself has no automated check. Manual check: drop `multipage.pdf` on the window.

### REQ-VIW-30: Open via command-line argument
- **Description:** When the application starts with a PDF path as argument, the application shall open that file.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture. Test `first_argument_is_the_startup_file` covers the path argument and the `--synctex-forward` flag. Gap: no automated check starts the application with a path. Manual check: start the application with the path of `multipage.pdf` and confirm that it opens.

### REQ-VIW-35: Open via operating system open request
- **Description:** When the operating system sends an open request for a PDF file, the application shall open that file, whether the application is starting or already running.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. Test `opened_pdf_urls_yield_pdf_paths_only` covers the URL filter. Test `open_before_frontend_ready_is_queued` covers the queue for a cold start. Gap: no automated check sends an Apple open-document event. Manual check: double-click `multipage.pdf` in Finder, or use "Open With", with a bundled macOS build, once with the application closed and once while it runs.

### REQ-VIW-40: Register as PDF handler
- **Description:** Where the user enables the option during installation, the application shall register itself as a handler for the `.pdf` file type.
- **Type:** Functional (ISO 25010: Compatibility)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Unit. Test `tauri_config_declares_pdf_file_association` parses `tauri.conf.json`. Manual. `multipage.pdf`. Gap: `bundle.fileAssociations` declares `pdf`, but Tauri 2 has no installer option for it. The install-time choice is not implemented. Manual check per OS still pending.

### REQ-VIW-50: Forward files to the running instance
- **Description:** When a second instance starts with a PDF path, the application shall open the file in the running instance and end the second instance.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. Test `forwarded_argument_is_the_startup_argument` checks the argument selection that the single-instance callback uses. Gap: no automated check starts a second process. Manual check: start a second instance with a path and confirm that the first window opens the file and the second process ends.

### REQ-VIW-60: One window per document
- **Description:** The application shall show each open document in its own window.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Dropped
- **Verification:** None. One window now holds many documents as tabs. [REQ-TAB-10](tabs.md#req-tab-10-open-in-a-tab) replaces this requirement.

### REQ-VIW-70: Password-protected documents
- **Description:** When the user opens a document that requires a user password, the application shall ask for the password and open the document after a correct entry.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `encrypted.pdf`, `encrypted-aes256.pdf`.

### REQ-VIW-80: Unreadable documents
- **Description:** If the application cannot parse a file, then the application shall show an error with the file name and the reason and keep other windows open.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `broken-xref.pdf`.

### REQ-VIW-90: Render fidelity
- **Description:** The application shall render each page so that its difference to the stored reference image stays below the golden-image threshold.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Golden. `multipage.pdf`, `mixed-pages.pdf`, `annotated-foreign.pdf`. Gap: no golden image harness and no reference images exist.

### REQ-VIW-100: Page sizes and page rotation
- **Description:** The application shall show each page in its own size and with its `/Rotate` value applied.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Golden. `mixed-pages.pdf`.

## Zoom

### REQ-VIW-110: Zoom steps
- **Description:** When the user runs `zoomIn` or `zoomOut`, the application shall change the zoom to the next step in the range 25--800 %.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-120: Fit width and fit page
- **Description:** When the user runs `fitWidth` or `fitPage`, the application shall set the zoom so that the current page fills the window width or the full window.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `mixed-pages.pdf`.

### REQ-VIW-130: Zoom at pointer
- **Description:** When the user zooms with Ctrl or Cmd plus mouse wheel or with a pinch gesture, the application shall keep the document point under the pointer at the same screen position.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Component test of the wheel handler, unit test of the scroll anchor. Pinch gesture on macOS WebView is not verified.

### REQ-VIW-140: Sharp text at every zoom
- **Description:** When the zoom changes, the application shall re-render visible pages at the device pixel ratio of the new zoom.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit `REQ-VIW-140` in `src/model/zoom.test.ts` checks that the tile scale is the zoom times the device pixel ratio without rounding. One tile pixel then fills one device pixel. Test `edge_tiles_are_cut_to_the_remaining_page_size` in `crates/pdf/src/lib.rs` checks that edge tiles are cut to the page size. Manual check on 2026-12-22: at 195 percent zoom, text has no doubled stems. Gap: no golden image test exists. Above a tile scale of 16, the browser scales the tiles up, so text is not sharp.

## View modes

### REQ-VIW-150: Continuous vertical mode
- **Description:** While the view mode is `continuous`, the application shall show all pages in one vertical scroll area.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-160: Single page mode
- **Description:** While the view mode is `single`, the application shall show one page at a time.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-VIW-170: Scroll past the page end in single page mode
- **Description:** While the view mode is `single`, when the user scrolls down past the bottom edge of the page, the application shall show the top of the next page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-175: Scroll past the page start in single page mode
- **Description:** While the view mode is `single`, when the user scrolls up past the top edge of the page, the application shall show the bottom of the previous page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-180: Side-by-side mode
- **Description:** While the view mode is `spread`, the application shall show two pages next to each other.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-VIW-190: Cover page in side-by-side mode
- **Description:** Where the option `spread.coverPage` is on, the application shall show the first page alone and pair the following pages as even-odd.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-200: Grid mode
- **Description:** While the view mode is `grid`, the application shall show page thumbnails in rows that fill the window width.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-VIW-210: Open a page from the grid
- **Description:** When the user activates a thumbnail in grid mode, the application shall switch to the previous view mode and show that page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

## Presentation

### REQ-VIW-212: Enter and leave presentation mode
- **Description:** When the user runs the presentation command, the application shall show the active document in the native full screen of the current display. When the user presses Escape, the application shall leave presentation mode and restore the previous window state and view mode.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-213: Hide the interface in presentation mode
- **Description:** While presentation mode is active, the application shall show only the current page on a plain dark background and hide the menu bar, toolbar, ribbon, tab bar, sidebar and banners.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-214: Fit one page in presentation mode
- **Description:** While presentation mode is active, the application shall show one page at a time, fitted and centered in the display, and shall announce each page change to assistive technology.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-215: Navigate in presentation mode
- **Description:** While presentation mode is active, when the user presses an arrow key, Space, Page Up, Page Down, Home or End, clicks, or turns the mouse wheel, the application shall show the matching page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-216: Go to a page by number in presentation mode
- **Description:** While presentation mode is active, when the user types a page number and presses Enter, the application shall show that page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-217: Hide the pointer when idle
- **Description:** While presentation mode is active, when the pointer does not move for three seconds, the application shall hide the pointer.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-218: Black and white screen
- **Description:** While presentation mode is active, when the user presses B or W, the application shall show a black or white screen until the user presses a key or clicks.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-219: Keep the display awake
- **Description:** While presentation mode is active, the application shall prevent the operating system from turning the display off.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Manual. Needs a display with a sleep timer; the platform call has no test seam.

## Navigation

### REQ-VIW-220: Page indicator
- **Description:** The application shall show the current page number and the total page count.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-230: Go to page
- **Description:** When the user enters a page number or a page label, the application shall show that page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-240: Next, previous, first, last page
- **Description:** When the user runs `nextPage`, `prevPage`, `firstPage`, or `lastPage`, the application shall show the matching page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-250: Internal links
- **Description:** When the user activates a link to a destination in the same document, the application shall show the destination page and position.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-VIW-260: Web links
- **Description:** When the user activates a link with the scheme `http`, `https`, or `mailto`, the application shall open the target with the default handler of the operating system.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `javascript-launch.pdf`.

### REQ-VIW-270: Block other link schemes
- **Description:** If a link uses a scheme other than `http`, `https`, or `mailto`, then the application shall not open the target and shall show the target as text.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-280: Link target preview
- **Description:** While the pointer rests on a link, the application shall show the link target.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`. Component test of the link title (native tooltip) of web links and the accessible name of internal links. Internal links show their target as a preview (REQ-VIW-285).

### REQ-VIW-285: Internal link hover preview
- **Description:** While the pointer rests on a link or an outline entry whose destination is in the same document, the application shall show, without navigating, a popup with the part of the destination page that holds the destination's entry (such as a bibliography item), or, where the page text yields no entry, a page-wide window that starts at the destination, and shall close the popup when the user presses Escape, scrolls, clicks, or moves focus away from the window.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `crates/pdf/src/lib.rs` reads the destination's left and top from `/XYZ`, `/FitH`, `/FitBH`, `/FitV`, `/FitR` and `/Fit` views and the page words on pages turned by 0, 90, 180 and 270 degrees with an offset MediaBox. `crates/pdf/src/select.rs` covers how words split. `src/model/entryBox.test.ts` (ported from SaiLoR) covers the entry fit. `src/model/linkPreview.test.ts` covers the fallback window, the size cap, the fit to the window, tiles, placement and the cache. `src/ui/LinkPreview.test.tsx` covers the delay, the entry crop, the fallback, Escape until the pointer leaves, closing on scroll, wheel, click and window blur, web links without preview, and a new document revision. `src/ui/Outline.test.tsx` covers outline entries. Gap: no automated visual check of the popup in the running app.

### REQ-VIW-290: Back and forward history
- **Description:** When the user runs `back` or `forward`, the application shall return to the view position before or after the last jump by link, outline, go-to-page, or search.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-VIW-300: Outline panel
- **Description:** Where the document has an outline, the application shall show the outline as a tree, mark the entry of the current page, move the mark when the page changes, and scroll the panel so that the marked entry sits in the center. Near the start or end of the list, the entry sits as close to the center as the scroll range allows. When the user selects an entry, the application shall show its destination.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `src/ui/Outline.test.tsx` covers the current-entry mark, the move of the mark with the page, no repeated scroll on the same page, and reduced motion. `src/model/outline.test.ts` covers the entry for the current page. Gap: no automated test selects an entry and checks the destination. Manual: select an entry in `outline.pdf` and confirm that the page changes.

### REQ-VIW-301: Collapsible outline
- **Description:** Where an outline entry has children, the application shall hide the children until the user expands the entry, and shall expand the parents of the entry for the current page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `src/ui/Outline.test.tsx`.

### REQ-VIW-302: Close and reopen the sidebar
- **Description:** When the user selects the close button of the sidebar, the application shall hide the sidebar. When the user runs the command `sidebar`, the application shall show it again.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `src/ui/a11y.test.tsx`.

### REQ-VIW-303: Sidebar tabs
- **Description:** The application shall show tabs in the sidebar that switch between page thumbnails, the outline, and annotations.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `src/ui/a11y.test.tsx`.

### REQ-VIW-311: New window
- **Description:** When the user runs the command `window.new`, the application shall open an empty window with its own tab bar. A file that the user opens in a window shall open as a tab in that window. A file that is already open shall focus its tab and its window. Closing a window shall close its documents and shall not restore or overwrite the saved session.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `src/ui/a11y.test.tsx` and `src-tauri/src/main.rs` (`open_in_window_*` tests) cover the routing. Gap: no real WebView run. Manual: run `window.new`, open a different file in each window, close one window, and confirm that the other window keeps its tabs.

## Text

### REQ-VIW-310: Select and copy text
- **Description:** When the user selects text on a page and runs `copy`, the application shall put the selected text in reading order on the clipboard.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: store test `REQ-VIW-310 copy puts the selected text on the clipboard`, Page test `REQ-VIW-310 Mod+C copies the selection`, and the floating menu test. Gap: no E2E run of the clipboard in the real app. `Mod+C` works only while a page has focus, so text inputs keep their own copy.

### REQ-VIW-315: Select text by dragging
- **Description:** When the user presses the pointer on text and drags, the application shall select the characters from the press point to the pointer, in reading order, across lines and pages.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: pdf `hit_test_returns_the_character_under_the_point` and `text_span_gives_lines_and_char_count`, Page test `REQ-VIW-315 a drag over text selects the characters between press and release`, and `textsel.test.ts`. Gap: the Page test uses mocked IPC, so no real pointer run on `multipage.pdf` exists. Shift+click extends a selection, but no test covers it. A press on a point with no character clears the selection.

### REQ-VIW-316: Extend a text selection with the keyboard
- **Description:** When the page has focus and a text selection exists or the select tool is active, and the user presses Shift+Arrow or Mod+Shift+Arrow, the application shall move the end of the selection by one character or by one word.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: Page test `REQ-VIW-316 Shift+arrows move the selection by character and Mod+Shift+arrows by word`, and `REQ-VIW-316 stepping the focus crosses page edges` in `textsel.test.ts`. Gap: Shift+Up and Shift+Down do nothing. The keyboard path has no run on `multipage.pdf`.

### REQ-VIW-317: Select a word or a line with a multi-click
- **Description:** When the user double-clicks text, the application shall select the word under the pointer, and when the user triple-clicks text, the application shall select the line under the pointer.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Tests: pdf `unit_bounds_expand_to_word_and_line`, and Page test `REQ-VIW-317 a double click selects a word and a triple click selects a line`. Gap: a word ends at punctuation and at a hyphen. A paragraph is not a unit, so a triple click selects one line.

### REQ-VIW-318: Select all text on a page and clear the selection
- **Description:** When the user presses `Mod+A` on a focused page, the application shall select all text of that page, and when the user presses Escape on a focused page with a selection, the application shall clear the selection.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `multipage.pdf`. Test: Page test `REQ-VIW-318 Mod+A selects the page and Escape clears`. Gap: select all covers one page, not the document. The shortcut does not run when no page has focus.

### REQ-VIW-320: Search text
- **Description:** When the user searches for a term, the application shall mark all matches in the document and show the first match after the current position.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-VIW-330: Next and previous match
- **Description:** When the user runs `findNext` or `findPrev`, the application shall show the next or previous match and wrap at the document end.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

## Session

### REQ-VIW-340: Restore view state per file
- **Description:** When the user opens a file again, the application shall restore the last view state of that file.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-VIW-350: Recent files
- **Description:** The application shall list the ten most recently opened files and open a file when the user selects it.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

---

## Print

### REQ-VIW-360: Print
- **Description:** When the user runs `file.print`, the application shall open the native print dialog of the operating system, which offers printer, page range, copies, scale or fit, and duplex.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Manual on macOS, Windows, and Linux. `multipage.pdf`. Gap: the print dialog comes from the WebView print call (`app_print`). No automated check drives it. Manual check on macOS, Windows, Linux: run `file.print` and confirm printer, page range, copies, scale, duplex.

### REQ-VIW-370: Print annotations and form values
- **Description:** When the application prints a document, the application shall print the annotations, form values, and unsaved edits as they appear on screen.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. `acroform.pdf`. Test `print_tile_shows_form_values` covers that a print tile with annotations shows the form values. The print path renders each page with the screen renderer, so the printed page matches the screen. Gap: no flattened print file exists, so no `pdftoppm` check runs. Unsaved edits have no automated check. Manual check: print `acroform.pdf` with filled fields and unsaved edits, and compare with the screen.

### REQ-VIW-380: Print selected pages
- **Description:** When the user runs `file.printSelection` with pages selected in the thumbnail panel, the application shall print only the selected pages.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit of the print page list. `mixed-pages.pdf`.

### REQ-VIW-381: Print dialog
- **Description:** When the user runs `file.print` or `file.printSelection`, the application shall open an in-app print dialog that shows the print options and the resulting page and sheet count before the operating system print dialog opens.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit of the dialog form. Test `PrintDialog.test.tsx` covers the summary for the default options. Manual check: open the dialog on `multipage.pdf` and confirm the summary.

### REQ-VIW-382: Page range
- **Description:** When the user enters a page range such as `1-3,5,8-`, the application shall print each listed page once in ascending order, and shall disable printing when the text names a page outside 1 to the page count.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit `parseRanges` in `print.test.ts` and dialog test `PrintDialog.test.tsx` for a range outside the document.

### REQ-VIW-383: Page source, parity, and reverse order
- **Description:** The application shall print the pages of the chosen source (all, current, selected, or range). When the user selects odd or even pages, the application shall keep only pages with that 1-based number. When the user selects reverse order, the application shall print the pages last to first.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit `printPages` in `print.test.ts`.

### REQ-VIW-384: Copies and collate
- **Description:** When the user sets copies above 1, the application shall print the page sequence that many times. With collate on, the whole sequence repeats. With collate off, each page repeats before the next page.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit `printSequence` in `print.test.ts`. Manual: set copies in the dialog and keep the system copy count at 1.

### REQ-VIW-385: Pages per sheet
- **Description:** When the user selects 1, 2, 4, 6, or 9 pages per sheet, the application shall place the pages on each sheet in reading order, in a grid that follows the sheet orientation. Unused cells stay empty.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit `sheets` and `sheetGrid` in `print.test.ts`. Manual check of a 4-up print on macOS.

### REQ-VIW-386: Orientation, scale, and margins
- **Description:** The application shall set the sheet orientation (automatic, portrait, or landscape), scale each page to fit the sheet, to actual size, or to a custom percentage, and set the page margin (none, narrow, default, or wide) with a CSS `@page` rule.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit `pageRule` and `cssPx` in `print.test.ts`. Manual: confirm orientation, scale, and margins on macOS, Windows, and Linux. Gap: WebKit support for `@page size` and `margin` is not verified.

### REQ-VIW-387: Grayscale printing
- **Description:** When the user turns on grayscale, the application shall print the pages in grayscale.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. Test `PrintDialog.test.tsx` covers that the grayscale choice reaches the print job. Gap: no automated check drives the webview print, so the CSS filter is checked manually.

### REQ-VIW-388: Annotations and form values switch
- **Description:** When the user turns off annotations, the application shall print the pages without annotations and without form values. The switch is on by default.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. Test `PrintDialog.test.tsx` covers that the switch reaches the print job. Gap: form values have no separate switch, because the tile route ties them to annotations.

### REQ-VIW-389: Two-sided printing hint
- **Description:** The application shall show the two-sided setting as a hint only. The application shall not change the print job for it. The system print dialog sets the duplex mode.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. Test `PrintDialog.test.tsx` covers that the hint appears and the choice is stored. Manual: confirm that the system print dialog still offers duplex.

### REQ-VIW-390: Page minimap
- **Description:** Where the user turns on the page minimap, the application shall show a small overlay in the top-right corner of the continuous document view, inset 12 px. The overlay shall be 100 px wide and at most 170 px high, or 25% of the view height if that is lower. The overlay shall be hidden when the view is shorter than 240 px. The overlay shall show a scaled-down column of the pages around the reading position. The page width in the overlay shall equal the overlay width. The reading position shall stay at a fixed marker in the overlay, and the pages shall scroll under the marker. When the page is wider than the view, the viewport box shall show only the visible part of the page width. When the whole page width is visible, the viewport box shall span the full width. A click or drag on the overlay shall scroll the document view horizontally and vertically. The minimap shall be off by default.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. Tests `src/model/minimap.test.ts` cover the overlay size and hide threshold, the zoom-aligned page tops, the marker mapping, the page span, the horizontal viewport box (narrow at zoom, clamped at page edges, full width at fit zoom) and the horizontal and vertical scroll mapping. `profiles.test.ts` covers the default and the saved setting. Manual: scroll with the wheel and confirm that the pages move under the marker.

### REQ-VIW-391: Context menu in the page
- **Description:** When the user right-clicks a page with a text tool, the application shall show a context menu. If text is selected, the menu shall offer copy, select all, the word count of the selection, highlight, underline and strikeout, and shall appear above the selection. If no text is selected, the menu shall offer previous page, next page, fit page, fit width, 100%, zoom in and zoom out at the pointer.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. Tests: Page tests `REQ-VIW-391 ...`. Gap: no run in the real app.

### REQ-VIW-392: Hide the ribbon
- **Description:** When the user presses the toggle at the end of the ribbon tabs, the application shall hide or show the ribbon panel below the tabs. A click on a ribbon tab shall show the panel. The panel shall be shown by default, and the choice shall persist.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit. Test: App test `REQ-VIW-392 ...`.

## Live reload

### REQ-LIV-10: No held handle
- **Description:** The application shall close every handle on a source file before the read or write that opened it returns.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration on Windows, macOS, Linux. `latex/` rebuild script. Covered on macOS by `external_truncate_then_write_succeeds_and_reloads` and `external_delete_then_recreate_succeeds_and_reloads` in `crates/watch`. Pdfium loads from bytes, so it holds no file. Gap: Windows is not run. `latex/` does not exist in the repository.

### REQ-LIV-20: External writes succeed
- **Description:** While a document is open, the application shall not prevent another process from writing, truncating, replacing, renaming, or deleting the source file.
- **Type:** Non-functional (ISO 25010: Compatibility)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration on Windows, macOS, Linux. `latex/` rebuild script. Covered on macOS by `external_truncate_then_write_succeeds_and_reloads`, `external_delete_then_recreate_succeeds_and_reloads` and `rename_over_the_source_file_reloads` in `crates/watch`. Gap: Windows is not run. `latex/` does not exist in the repository.

### REQ-LIV-30: Reload after change
- **Description:** When the source file content changes and then stays unchanged for the settle interval, the application shall reload the document within 1 s.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `latex/` rebuild script. Test covers the watcher latency with the 300 ms settle interval. The reload render step is not timed.

### REQ-LIV-40: Configurable settle interval
- **Description:** The application shall let the user set the settle interval between 100 ms and 5000 ms.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Test covers the default of 300 ms, the range check in the settings store, and the settings field. A new value applies to documents opened later.

### REQ-LIV-50: Keep view state on reload
- **Description:** When the application reloads a document, the application shall keep the page, zoom, view mode, and scroll offset within the page.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. Store test `REQ-LIV-50 reload keeps the page, zoom and view mode` covers the page, zoom and view mode. Store test `REQ-LIV-50 reload keeps the scroll offset of the document` and App test `REQ-LIV-50 reload restores the scroll offset of the document` cover the scroll offset. No E2E test: the `latex/` rebuild script does not exist in the repository.

### REQ-LIV-60: Fewer pages after reload
- **Description:** If the reloaded document has fewer pages than the current page number, then the application shall show the last page.
- **Type:** Functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture. Store test.

### REQ-LIV-70: Keep the good version during a rebuild
- **Description:** If the source file is missing, empty, or not parseable at reload time, then the application shall keep the good version on screen, show a status message, and retry on the next change.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`, truncated copy.

### REQ-LIV-80: Replace by rename
- **Description:** When another process replaces the source file by rename, the application shall reload the document the same way as after an in-place write.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `latex/` rebuild script in rename mode. Watcher test.

### REQ-LIV-90: Ignore unchanged content
- **Description:** If the source file changes its timestamp but not its content, then the application shall not reload the document.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`. Watcher test.

### REQ-LIV-100: Protect edits from reload
- **Description:** If the source file changes while the document is dirty, then the application shall not reload and shall ask the user to reload, save as a new file, or keep the edits.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit of the banner and store actions. Gap: no E2E run with the `latex/` rebuild script. The banner offers reload from disk, save as, and keep my edits. The backend reload command has no automated test.

### REQ-LIV-110: Turn live reload off
- **Description:** When the user turns live reload off for a window, the application shall stop reloading that document until the user turns it on.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. Watcher test and store test. The `liveReload` command is per document. A change made while live reload is off loads when the user turns it on.

### REQ-LIV-120: Ignore own saves
- **Description:** When the application saves a document, the application shall not treat the resulting file change as an external change.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. No fixture.

### REQ-LIV-130: Polling fallback
- **Description:** If the operating system cannot report changes for the folder of the source file, then the application shall check the file every second.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. Watcher test with polling forced. Gap: the switch to polling after a failed native watch has no test, and no run with the `latex/` rebuild script exists.
