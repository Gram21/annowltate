<p align="center">
  <img src="assets/logo.svg" alt="annowltate" width="320">
</p>

annowltate is a free PDF reader and editor. It is open source under GPL-3.0-only. It needs no account and no subscription.

Status: version 0.7.2, early development. The features below work and have automated tests. The interface has not had a full visual review on all platforms.

## Features

| Area | What it does |
|---|---|
| Viewing | Opens PDFs in tabs. Shows continuous, single-page, side-by-side, grid, and presentation views. Offers zoom, outline, page grid, history navigation, text search, and text copy. |
| Live reload | Reloads a file when another program changes it on disk. The app does not lock the file. |
| Tabs | Groups tabs by name and color. Pins tabs. Restores the last session. |
| SyncTeX | Jumps from a LaTeX source line to the PDF position, and back. Works with your editor. |
| Annotations | Highlights, underlines, strikes out, draws rectangles, ellipses, ink, sticky notes, and free text. Writes standard PDF annotations. |
| Forms | Fills text fields, check boxes, radio buttons, and choice fields. Resets and flattens forms. |
| Signatures | Imports a signature image, removes its background, and recolors it. Places it on a page. It is not a digital signature. |
| Redaction | Marks areas, text, and search matches. Removes the marked content and writes a new file without earlier revisions. |
| Page operations | Reorders, deletes, rotates, and extracts pages. Inserts blank pages or pages from another file. Merges and splits files. |
| OCR | Recognizes text on scanned pages. Adds an invisible text layer. Supports 15 languages. |
| PDF/A | Checks a file for PDF/A-2b problems. Converts to PDF/A-2b or PDF/A-2u. |
| Metadata | Shows and edits document information and XMP metadata. |
| Printing | Prints through the system print dialog. Prints annotations and form values on request. |
| Interface | Uses English or German. Offers light and dark themes. Lets you change the menu, toolbar, and shortcuts. Undoes and redoes edits. |

Planned, not built yet: install-time PDF file association, moving tabs between windows, self-update, and PAdES digital signatures. The [requirements](docs/requirements/index.md) list the status of each item.

## Platforms

| System | Minimum version |
|---|---|
| macOS | macOS 12 or later on Apple silicon. The release has no Intel build. |
| Windows | Windows 10 version 1809 or later, or Windows 11, with WebView2. |
| Linux | x64 or arm64, glibc 2.35 or later, and WebKitGTK 4.1. |

Caution: The maintainer has not tested the Linux and Windows installers. Test them before you rely on them.

## Download and install

1. Open the [GitHub releases page](https://github.com/Gram21/annowltate/releases).
2. Download the installer for your system:

| System | File |
|---|---|
| macOS | DMG |
| Windows | NSIS installer (`.exe`) |
| Linux | AppImage, deb, or rpm package |

### Install on macOS

Use the install script or Homebrew. Both need Apple silicon, and both skip the macOS warning.

```sh
curl -fsSL https://raw.githubusercontent.com/Gram21/annowltate/main/scripts/install-macos.sh | sh
```

```sh
brew install --cask gram21/tap/annowltate
```

To install the DMG by hand, use the steps below. The app has no Apple notarization. macOS blocks the first start.

1. Open the downloaded DMG. Drag annowltate to Applications.
2. Start annowltate. Click Done when macOS shows the warning.
3. Open System Settings > Privacy & Security.
4. Scroll down. Click Open Anyway next to annowltate.
5. Confirm with your password.

If macOS reports that the app is damaged, run `xattr -dr com.apple.quarantine /Applications/annowltate.app`.

Caution: Run the `xattr` command only for a release that you downloaded from the releases page.

### Use OCR

OCR needs components that the app downloads on demand. To install them:

1. Open Tools > OCR components.
2. Select the engine and the languages that you need.
3. Confirm the download. The app shows the total size first.

Run OCR after the download finishes. OCR then works without a network connection.

## Privacy and network use

- The app does not collect or send usage data.
- The app connects to the network only for these actions:
  - The update check. You can turn it off in Settings.
  - Links that you open.
  - The OCR component download that you start.
- The OCR engine runs on your computer. It does not send your document anywhere.
- PDF/A conversion with Ghostscript is optional. The app uses Ghostscript only when it is installed and you choose it.

## Developers

Read [DEVELOPMENT.md](DEVELOPMENT.md) to build, test, and change the app.
Read [CONTRIBUTING.md](CONTRIBUTING.md) to report issues and send changes.
Read [SECURITY.md](SECURITY.md) to report a security problem.

## Documents

| Document | Content |
|---|---|
| [Requirements](docs/requirements/index.md) | What the app must do, and the status of each item |
| [Architecture](docs/plan/architecture.md) | How the app is built |
| [Architecture diagrams](docs/architecture/c4.md) | Generated from code. Do not edit by hand. |
| [Assumptions](ASSUMPTIONS.md) | Open decisions and their status |
| [Development](DEVELOPMENT.md) | Build, test, and contribute |
| [Changelog](CHANGELOG.md) | Changes in each version |

## Licence

GPL-3.0-only. See [LICENSE](LICENSE). The app bundles pdfium. It downloads Tesseract (Apache-2.0) and its language data on demand.
