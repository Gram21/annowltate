# Requirements: SyncTeX

SyncTeX links positions in LaTeX sources to positions in the PDF.
Forward search goes from the editor to the PDF. Inverse search goes from the PDF to the editor.
See the [index](index.md) for the glossary, fields, and fixtures.
The crate `annowltate-synctex` implements the port `SourceMap` ([architecture](../plan/architecture.md#rust-crates)).
All tests use the fixture `synctex/`: `main.tex`, `chapter.tex`, `main.pdf`, and `main.synctex.gz` from `pdflatex -synctex=1`.

---

## Forward search

### REQ-SYN-10: Forward search from the command line
- **Description:** When the application starts with `--synctex-forward <tex>:<line>:<column> <pdf>`, the application shall open the PDF and scroll to the position that SyncTeX gives for that source line.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `synctex/`.

### REQ-SYN-20: Forward search into the running instance
- **Description:** When a second instance starts with `--synctex-forward`, the application shall run the forward search in the running instance, activate the tab of the PDF, and end the second instance.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `synctex/`.

### REQ-SYN-30: Mark the target
- **Description:** When a forward search finds a position, the application shall mark the target line on the page for two seconds.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `synctex/`.

### REQ-SYN-40: Column is optional
- **Description:** If the forward search argument has no column or column 0, then the application shall use the first box of the line.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `synctex/`.

## Inverse search

### REQ-SYN-50: Inverse search by click
- **Description:** When the user clicks on a page with Ctrl on Windows and Linux or Cmd on macOS, the application shall find the source file, line, and column for that point and run the editor command.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit on the page component (Ctrl+click calls the inverse search) and on the backend (inverse hit runs a stub editor command that writes its arguments to a file). No end-to-end test joins both. `synctex/`.

### REQ-SYN-60: Configurable editor command
- **Description:** The application shall let the user set the editor command as a program and an argument list in which `%f`, `%l`, and `%c` stand for the source file, the line, and the column.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-SYN-70: Editor presets
- **Description:** The application shall offer presets for VS Code (`code --goto %f:%l:%c`), TeXstudio (`texstudio %f --line %l:%c`), Zed (`zed %f:%l:%c`), Vim (`vim +%l %f`), and Emacs (`emacsclient -n +%l:%c %f`) and a custom entry.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. No fixture.

### REQ-SYN-80: No shell for the editor command
- **Description:** When the application runs the editor command, the application shall start the program directly with the substituted arguments, pass `%f` as an absolute path of an existing file, and shall not pass the command to a shell. When the user saves a changed editor command, the application shall show a native confirmation dialog that lists every argument escaped. If the user declines, the application shall keep the old command and return `synctex.editor_declined`.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit with a file name that contains shell metacharacters. No fixture. Unit: `only_a_new_editor_command_needs_confirmation` and `command_line_shows_every_argument_escaped` in `src-tauri/src/synctex.rs`. UI: the test `REQ-SYN-80 says the editor command is unchanged when the user declines the native confirmation` in `src/ui/Settings.test.tsx`. Gap: no test shows the native dialog.

## SyncTeX files

### REQ-SYN-90: Find the SyncTeX file
- **Description:** When a forward or inverse search starts, the application shall read `<name>.synctex.gz` or `<name>.synctex` next to the PDF `<name>.pdf` and prefer the newer file.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `synctex/`.

### REQ-SYN-100: Relative source paths
- **Description:** The application shall resolve relative source paths in the SyncTeX file against the folder of the PDF and compare source paths after normalization of `./`, `..`, and letter case on case-insensitive file systems.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit. `synctex/`.

### REQ-SYN-110: Missing SyncTeX data
- **Description:** If no SyncTeX file exists or the file has no entry for the position, then the application shall show a notice that names the missing file or position and shall not open the editor.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration. `multipage.pdf`.

### REQ-SYN-120: SyncTeX after live reload
- **Description:** When a live reload loads a new version of the PDF, the application shall read the SyncTeX file again before the next search and shall not hold a handle on the SyncTeX file.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Integration with the `latex/` rebuild script. `synctex/`.

### REQ-SYN-130: Damaged SyncTeX file
- **Description:** If the SyncTeX file is truncated or cannot be parsed, then the application shall show a notice and keep the document open.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit with a truncated copy. `synctex/`.
