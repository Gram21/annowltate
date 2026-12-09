# Requirements: Tabs and Tab Groups

One window holds many documents as tabs. The model follows Firefox tabs and tab groups.
See the [index](index.md) for the glossary, fields, and fixtures.
The per-window tab model is in the [architecture](../plan/architecture.md#14-tabs-and-windows).

---

## Tabs

### REQ-TAB-10: Open in a tab
- **Description:** When the user opens a document, the application shall show the document in a new tab of the active window and make that tab active.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on tab model. No fixture.

### REQ-TAB-20: Switch tabs
- **Description:** When the user selects a tab or runs `tab.next` or `tab.prev`, the application shall show the document of that tab with its view state.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`, `mixed-pages.pdf`.

### REQ-TAB-30: Same file once per window
- **Description:** If the user opens a file that a tab of the window already shows, then the application shall activate that tab instead of a new tab.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on `doc_for_path` in `src-tauri/src/main.rs`. No fixture.

### REQ-TAB-40: Close tab
- **Description:** When the user runs `tab.close`, the application shall close the active tab and activate the tab to its right, or else the tab to its left. When no tab is open, the application shall close the window.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on tab model. No fixture.

### REQ-TAB-45: Close tab shortcut
- **Description:** When the user presses Cmd+W on macOS or Ctrl+W on other systems, the application shall run `tab.close`.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `src/model/commands.test.ts` checks that `tab.close` has the shortcut `mod+w`. The key format for each system is checked by `src/model/shortcuts.test.ts`. No fixture.

### REQ-TAB-50: Reorder by drag
- **Description:** When the user drags a tab to a new position in the tab bar, the application shall move the tab to that position.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-TAB-60: Pin tab
- **Description:** When the user runs `tab.pin`, the application shall move the tab to the pinned area at the left, show only its icon, and keep it out of `tab.close` for all tabs.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on the tab model. No fixture.

### REQ-TAB-70: Reopen closed tab
- **Description:** When the user runs `tab.reopenClosed`, the application shall open the last closed tab again at its old position, group, and view state.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on the tab model. No fixture.

## Tab groups

### REQ-TAB-75: Rename tab
- **Description:** When the user double-clicks a tab, presses F2 on a focused tab, or runs "Rename tab" from the tab menu, the application shall show an inline text field with the tab name. When the user presses Enter or leaves the field, the application shall set the tab name. When the user presses Escape, the application shall keep the old name. When the new name is empty, the application shall show the file name again. The rename shall not change the file on disk.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Gap:** The name is saved with the session and with saved groups. A file that the user opens again with File > Open shows its file name, not the saved name.
- **Verification:** Unit on `renameTab`, `sortTabs`, and `placeTabs` in the tab model, on the tab bar, and on the session IPC round trip. Rust unit `session_tab_without_name_loads_and_name_round_trips` in `src-tauri/src/main.rs`. No fixture.

### REQ-TAB-80: Create group
- **Description:** When the user runs `group.new` on one or more tabs, the application shall create a tab group with a name and a color and put the tabs into it.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the tab model. No fixture.

### REQ-TAB-90: Name and color
- **Description:** When the user runs `group.rename` or `group.setColor`, the application shall change the name or the color of the group label and of the group tabs.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the tab bar component. No fixture.

### REQ-TAB-100: Collapse group
- **Description:** When the user runs `group.collapse` or clicks the group label, the application shall hide or show the tabs of that group. While a tab of a collapsed group is active, the application shall keep that tab visible and shall hide it when another tab becomes active.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the tab model. No fixture.

### REQ-TAB-110: Move between groups
- **Description:** When the user drags a tab onto a group or runs `tab.moveToGroup`, the application shall move the tab into that group, and when the user drags it out of all groups, the application shall remove it from its group.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-TAB-112: Drop next to a grouped tab
- **Description:** When the user drops a tab on the left or right half of a grouped tab, the application shall place the tab on that side and add it to the group. If the user drops the tab on the outer quarter of the first or last tab of the group, on the left half of the group name, or holds Alt on such a position, then the application shall place the tab next to the group and outside of it.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the tab model and the tab bar. No fixture.

### REQ-TAB-113: Group menu
- **Description:** When the user opens the context menu of a group name, the application shall offer to rename the group, change its color, collapse or expand it, remove all tabs from it, save and close it, and close it.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on the tab bar. No fixture.

### REQ-TAB-114: Save and reopen a group
- **Description:** When the user saves and closes a group, the application shall close its tabs under the close guard and keep the group, its tabs, and their view states in the settings. When the user opens a saved group, the application shall restore its tabs as a group and remove it from the saved groups.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on the saved group store and the tab bar. No fixture.

### REQ-TAB-115: Tab bar menu and sorting
- **Description:** When the user opens the context menu on an empty part of the tab bar, the application shall show the actions "Open saved tab group" and "Sort tabs". When the user points at "Sort tabs", the application shall show a submenu to sort ascending or descending by name, opening order, or page count. Pinned tabs shall stay first and groups shall stay contiguous.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on `sortTabs` and the tab bar menu. No fixture.

### REQ-TAB-120: Close group
- **Description:** When the user closes a group, the application shall close all tabs of the group under the close guard of [REQ-PLT-120](platform.md#req-plt-120-close-guard).
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on the store and the tab menu. No fixture.

## Windows

### REQ-TAB-130: Detach tab
- **Description:** When the user runs `tab.detach` or drags a tab out of the tab bar, the application shall move the tab to a new window and keep its document, edits, undo history, and view state.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E on `annotated-foreign.pdf`, not run yet. Partial: `detached_document_keeps_its_id_edits_and_path_lookup` in `src-tauri/src/main.rs`, `detachTab` tests in `src/state/store.test.ts`. `TabBar detach by drag` tests in `src/ui/TabBar.test.tsx`. Gap: `tab.detach` opens the document in a new window. Dragging a tab out of the tab bar calls the same detach in `TabBar.tsx`, but no real WebView run confirms the drop event. No E2E run covers the detach. Detached windows are not in the saved session. A file that a detached window shows does not raise that window. Quit and main-window close wait while a detached window has unsaved changes.

### REQ-TAB-140: Move tab to another window
- **Description:** When the user drops a tab on the tab bar of another window, the application shall move the tab to that window at the drop position.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Planned
- **Gap:** No drop target on a tab bar moves a tab to another window. The tab menu of a detached window offers `tab.moveToMain`, which moves the tab to the main window. It has no drop position. Manual verification in a real window has not run.
- **Verification:** Manual. `multipage.pdf`.

### REQ-TAB-150: Tab indicators
- **Description:** The application shall show in each tab the document title or file name, a dirty mark while the document is dirty, and a reload mark after a live reload of a background tab. The application keeps the reload mark until the user shows the tab.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the tab bar component. No fixture.

## Session

### REQ-TAB-160: Restore session
- **Description:** When the application starts without a file argument and the session start setting is `restore`, the application shall restore all windows, tabs, groups, pinned tabs, and view states of the last session.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`, `mixed-pages.pdf`.

### REQ-TAB-161: Start empty
- **Description:** When the application starts without a file argument and the session start setting is `empty`, the application shall start with no tabs.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the settings store and the settings dialog. No fixture.

### REQ-TAB-162: Ask at start
- **Description:** When the application starts without a file argument and the session start setting is `ask`, the application shall show a notice that asks whether to restore the tabs of the last session.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the start gate and the settings dialog. No fixture.

### REQ-TAB-164: Restore last session on demand
- **Description:** When the user runs the restore last session command, the application shall open the tabs, groups, and view states of the last session next to the open tabs and skip files that are already open.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the tab placement and the command. No fixture.

### REQ-TAB-166: Keep the last session
- **Description:** When the application saves a session that has tabs, the application shall keep it as the last session. A session without tabs shall not replace the last session.
- **Type:** Functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the session store. No fixture.

### REQ-TAB-170: Missing files on restore
- **Description:** If a file of the restored session no longer exists, then the application shall show the tab with a notice and the path and shall not stop the restore. The tab shall offer the actions to relocate the file and to close the tab.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. No fixture.

### REQ-TAB-180: Lazy load of background tabs
- **Description:** When the application restores a session, the application shall load only the active tab of each window and load other tabs when the user selects them.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Benchmark with 20 restored tabs. `large-1000p.pdf`.

## Resources

### REQ-TAB-190: Memory for background tabs
- **Description:** While a tab is in the background, the application shall drop its rendered tiles before the tiles of the active tab when the tile cache reaches its limit.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** MUST
- **Status:** Implemented
- **Gap:** The description names tile drops, but no tile cache exists. The built mechanism closes the pdfium handles of clean documents beyond 8 in the render actor. The document bytes stay. Memory use is not measured. No test covers a markup edit followed by eviction.
- **Verification:** Integration: `evicted_document_renders_the_same_after_reopen` and `unsaved_rotation_keeps_its_handle_past_the_limit` in `crates/pdf/src/lib.rs`. Real pdfium, `fixtures/multipage.pdf`.

### REQ-TAB-200: Live reload in background tabs
- **Description:** While a tab is in the background, the application shall keep live reload for its document and render the new version when the user selects the tab.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration: `background_document_reloads_while_another_document_is_active` in `crates/watch`. Two real files, no fixture. No test covers the render on tab selection.

### REQ-TAB-210: One watcher per document
- **Description:** If two tabs in any windows show the same file, then the application shall use one file watcher and one loaded document for both tabs.
- **Type:** Non-functional (ISO 25010: Performance Efficiency)
- **Priority:** SHOULD
- **Status:** Implemented
- **Gap:** A detached window holds the only tab of its document, so no test shows one path in two tabs. `detached_document_keeps_its_id_edits_and_path_lookup` covers a second window.
- **Verification:** Integration: `same_path_in_two_tabs_uses_one_document_and_one_watcher` and `concurrent_opens_of_one_path_create_one_document_and_one_watcher` in `src-tauri/src/main.rs`. Tauri mock app, real pdfium, `fixtures/multipage.pdf`.
