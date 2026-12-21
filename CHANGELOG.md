# Changelog

All notable changes to annowltate are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Preview the target of an internal link or outline entry while the pointer rests on it.

### Fixed

- Jump to the position of an internal link or outline entry, not only to its page.

## [0.6.0] - 2026-12-18

### Added

- Add a comment to marked text.
- Add a context menu to the page.
- Hide and show the ribbon.
- Add sidebar tabs, a collapsible outline and a new window command.

### Fixed

- Show the forward search target after the page renders. Route it to the window that owns the file.

## [0.5.0] - 2026-12-18

### Added

- Give every toolbar and ribbon command its own icon. Redraw unclear icons.
- Add the main commands to the native menu, with shortcuts and disabled states.
- Make the theme icon follow the current theme.
- Add a Zed preset for the editor command of inverse search.

### Changed

- Select sanitize by default when the user applies a redaction.
- Load the form fields of all pages in one call for each revision.

### Fixed

- Open a PDF that macOS passes as an open request. This covers a double-click in Finder, Open With, and a drop on the app icon.
- Show the continuous view icon as a page with scroll chevrons.

## [0.4.0] - 2026-12-14

### Added

- Add an optional page minimap beside the document view. The minimap works as a rolling overlay.
- Add a close button in the header of every dialog.
- Rename tabs inline for display.
- Keep tab names in the saved session.
- Add a weekly workflow that opens a pull request with dependency updates.
- Move a detached tab back to the main window from the tab menu.

### Changed

- Restyle the menus and the settings dialog. The settings dialog uses sections and toggles.
- Keep the outline and thumbnail panels on the current page.
- Center the current page in the outline and thumbnail panels.
- Cmd+W closes the current tab. When no tab is open, Cmd+W closes the window.
- Start a release build only when CI passes for the tagged commit.
- Free pdfium handles of background documents when more than eight documents are open.
- Set the minimum macOS version to 12.0.
- Remove the macOS Intel (x86_64) build from the release. Homebrew no longer provides Intel bottles for Tesseract.

### Fixed

- Restore Cmd+H. The macOS app menu has Hide, Hide Others, and Show All again.
- Localize the macOS Hide, Hide Others, and Show All menu items.
- Localize the default tab group name and align German terms.
- Shrink the page minimap and map the horizontal zoom viewport box.

## [0.0.3] - 2026-12-07

### Fixed

- Allow the ad-hoc signed macOS app to load the bundled pdfium library.

## [0.0.2] - 2026-12-07

### Fixed

- Ad-hoc sign the macOS app and document the first start.

## [0.0.1] - 2026-12-07

### Added

- Open PDF files in tabs. Show continuous, single-page, spread, grid, and presentation views.
- Zoom, navigate pages, and search text. Copy selected text.
- Show the document outline, and follow internal links with back and forward history.
- Reload a file when another program changes it. Keep the last good version when a reload fails.
- Group tabs, pin tabs, drag tabs to reorder them, and detach a tab into a new window.
- Restore the last session and list recent files. Restore the page and zoom per file.
- Reopen the last closed tab.
- Add highlight, underline, strike-out, shape, ink, sticky note, and free text annotations.
- Undo and redo edits. Show an annotation list and export annotations as Markdown.
- Fill, reset, and flatten form fields.
- Draw, type, or import a signature. Place the signature on a page.
- Redact areas, text, and search matches. Fall back to raster redaction when exact redaction fails.
- Rotate, delete, reorder, insert, merge, split, and extract pages.
- Jump between LaTeX source lines and PDF positions with SyncTeX.
- Recognize text on scanned pages with OCR. Choose the OCR languages.
- Download OCR components on demand.
- Check and convert documents to PDF/A-2b and PDF/A-2u.
- Show and edit document metadata and XMP metadata.
- Print through the system print dialog, with or without annotations.
- Open encrypted PDF files after a password prompt.
- Edit the toolbar, menus, and shortcuts with profile files.
- Use English or German. Use a light, dark, or system theme.
- Support keyboard access, a visible focus ring, and screen reader names.
- Check for updates at startup. Turn the check off in Settings.
- Add a setting that inverts page colors for dark rendering.
