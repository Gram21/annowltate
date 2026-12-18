# Requirements: Theme, Language, Toolbar, Menu and Profiles

See the [index](index.md) for the glossary, fields, and fixtures.

---

## Theme

### REQ-CFG-10: Light and dark theme
- **Description:** The application shall offer a light theme and a dark theme for all windows and dialogs.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-CFG-20: Follow the operating system
- **Description:** While the theme setting is `system`, the application shall use the theme of the operating system and follow its changes at run time.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture. Test of the CSS media query and of the theme attribute.

### REQ-CFG-30: Dark page rendering
- **Description:** Where the user turns on `view.invertPages`, the application shall show pages with inverted lightness and keep image hues.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Golden. `multipage.pdf`. Tests cover the command, the root attribute and the CSS filter rule. No golden image exists yet.

## Language

### REQ-CFG-40: English and German
- **Description:** The application shall show all user interface text in English or German.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit (locale key parity). No fixture. Locale parity test.

### REQ-CFG-50: Default language
- **Description:** When no language is stored, the application shall use the language of the operating system if it is supported and English otherwise.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Unit test of the locale fallback, the stored language, and its persistence through the settings IPC.

### REQ-CFG-60: Native menu language
- **Description:** When the user changes the language, the application shall rebuild the native menu in that language without a restart.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `src-tauri/src/menu.rs` (labels per locale) and `src/state/store.menu.test.ts` (a language change rebuilds the menu, the system language applies at start, a menu command runs its command). No fixture. Gap: no E2E test of the native menu. REQ-CFG-65 lists the menu content. The in-window `MenuBar.tsx` remains.

### REQ-CFG-65: Native menu commands
- **Description:** The native menu shall offer the main commands of the command registry with the shortcuts of the active profile. It shall hold the menus App, File, Edit, View, Go, Tabs, Tools, Window, and Help. While no document is open, the native menu shall disable the commands that need a document.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit: `src-tauri/src/menu.rs` checks that each menu command is a registered command with the same label, that the menu holds the key commands and every command with a default shortcut, and that only menu commands reach the frontend. `src/state/store.menu.test.ts` checks the shortcuts and the disabled commands that the frontend sends. No fixture. Gap: no E2E test opens the native menu. On macOS, the menu items show the shortcuts. The frontend key handler runs a shortcut once, and the menu item does not run it again. On Windows and Linux, the items show no shortcuts. Manual: open each native menu on macOS and press `Cmd+S`, then confirm one save.

### REQ-CFG-70: Add a language
- **Description:** The application shall support a new language after a developer adds one locale file and one entry in the language list.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Inspection of `docs/translations.md` steps. Unit test with a stub locale. Steps are in `docs/translations.md`. The language list is the `catalogs` object in `src/model/i18n.ts`.

### REQ-CFG-80: Complete locales
- **Description:** If a locale file lacks a key, has an extra key, has an empty value, or has different placeholders than English, then the build shall fail.
- **Type:** Non-functional (ISO 25010: Maintainability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-CFG-90: Localized numbers and dates
- **Description:** The application shall format numbers and dates with the active user interface language.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Zoom, page counts, page size, file size, and document dates use `formatNumber` and `formatDate`.

## Toolbar, menu and shortcuts

### REQ-CFG-100: Configure toolbar
- **Description:** The application shall let the user add, remove, and reorder commands and separators in the toolbar.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-CFG-110: Configure menu
- **Description:** The application shall let the user hide, show, and reorder commands within each top-level menu.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture. `src/model/profiles.test.ts` covers `menuOf`, `moveIn`, `removeIn`, and `addIn` (tests `REQ-CFG-110`). `src/model/commands.test.ts` covers the default menu. `src/ui/MenuBar.test.tsx` covers the menu bar. Gap: no E2E test. Manual: hide one command in Settings > Menu and confirm that the menu entry is gone.

### REQ-CFG-120: Configure shortcuts
- **Description:** The application shall let the user assign a keyboard shortcut to any command and reject a shortcut that another command in the same profile uses.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-CFG-125: Tab and print commands
- **Description:** The application shall register the commands `tab.new`, `tab.close`, `tab.reopenClosed`, `tab.next`, `tab.prev`, `tab.pin`, `tab.moveToGroup`, `group.new`, `group.rename`, `group.setColor`, `group.collapse`, `file.print`, `file.printSelection`, `synctex.inverseAtCursor`, and `synctex.setEditor` in the command registry, so that the user can place them in the toolbar, menu, and shortcuts.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit on the command registry. No fixture.

## Profiles

### REQ-CFG-130: Several profiles
- **Description:** The application shall store several profiles and let the user switch the active profile without a restart.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-CFG-140: Built-in profiles
- **Description:** The application shall provide the built-in profiles `Reader`, `Annotate`, and `Edit`, which the user can copy but not change or delete.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-CFG-150: Export and import profiles
- **Description:** The application shall export a profile to a JSON file and import a profile from a JSON file.
- **Type:** Functional (ISO 25010: Portability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-CFG-160: Reject invalid profiles
- **Description:** If an imported or stored profile fails schema validation or names an unknown command, then the application shall reject it with an error and keep the active profile.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-CFG-170: Reset to defaults
- **Description:** When the user runs `settings.reset`, the application shall restore default settings and the built-in profiles and keep the signature library.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-CFG-180: Persist settings
- **Description:** The application shall keep settings and profiles between sessions.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. No fixture.

### REQ-CFG-190: Tooltips on buttons
- **Description:** When the user hovers over or focuses a button, the application shall show a tooltip with the action name and, if the active profile binds a shortcut to the command, the shortcut on a smaller second line. The tooltip shall stay until the user presses Escape, moves the pointer away, or leaves the button.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. Tests in `src/ui/Tooltip.test.tsx` and `src/model/shortcuts.test.ts`.

### REQ-CFG-200: Close button on every dialog
- **Description:** While a dialog is open, the application shall show a close button in a header at the top of the dialog, and the header shall stay visible while the dialog content scrolls.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. `src/ui/DialogHeader.test.tsx` covers the close button, Escape, the focus order, and the German name of the close button. The sticky header and the 28 px close target are CSS rules in `src/ui/theme.css`, checked by inspection. The other dialogs that use `DialogHeader` have no individual test. Manual: open each dialog and scroll it.

### REQ-CFG-210: Settings dialog sections
- **Description:** When the user opens the settings dialog, the application shall group the settings in the sections profile, general, updates, and SyncTeX. A checkbox shall save its value when the user changes it.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture. `src/ui/Settings.test.tsx` checks the four section headings (`REQ-CFG-210`) and the update check checkbox (`REQ-PLT-60`). The same file covers the session start choice, the settle interval, and the author name. `src/ui/MenuBar.test.tsx` checks that Settings has its own menu. Gap: no test changes the cover page or minimap checkbox in the dialog. `src/model/profiles.test.ts` covers their stored defaults.
