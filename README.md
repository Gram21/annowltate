<p align="center">
  <img src="assets/logo.svg" alt="annowltate" width="320">
</p>

annowltate is a free PDF reader and editor. It is open source under GPL-3.0-only. It needs no account and no subscription.

Status: version 0.8.0, early development. The features below work and have automated tests. The interface has not had a full visual review on all platforms.

## Features

| Area | What it does |
|---|---|
| Viewing | Opens PDFs in tabs. Shows continuous, single-page, side-by-side, grid, and presentation views. Offers zoom, outline, page grid, history navigation, text search, and text copy. |
| Live reload | Reloads a file when another program changes it on disk. The app does not lock the file. |
| Tabs | Groups tabs by name and color. Pins tabs. Moves a tab to its own window. Restores the last session. |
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

Planned, not built yet: install-time PDF file association, dragging tabs onto another window, and PAdES digital signatures. The [requirements](docs/requirements/index.md) list the status of each item.

## Install

| System | Quickest way | Minimum version |
|---|---|---|
| [macOS](#macos) (Apple silicon) | Install script or Homebrew | macOS 12 |
| [Windows](#windows) (x64) | Run `annowltate_<version>_x64-setup.exe` | Windows 10 1809, with WebView2 |
| [Linux](#linux) (x64, arm64) | AppImage, deb, or rpm package | glibc 2.35, WebKitGTK 4.1 |

Downloads are on the [latest release](https://github.com/Gram21/annowltate/releases/latest) page.
You do not need the `.sig`, `.app.tar.gz`, `tesseract-*`, `latest.json`, or `sbom-*` files. The app uses some of them.
`SHA256SUMS.txt` lists the checksums.

The releases have no Apple or Microsoft code signature. macOS and Windows warn about downloaded installers.

Caution: The maintainer has not tested the Linux and Windows installers. Test them before you rely on them.

### macOS

The release has no Intel build. Use one of these commands. Both open the app without the macOS warning.

Install script:

```sh
curl -fsSL https://raw.githubusercontent.com/Gram21/annowltate/main/scripts/install-macos.sh | sh
```

The script checks the download against `SHA256SUMS.txt`. It installs to `/Applications`, or to `~/Applications` if `/Applications` is not writable. Run it again to update.

Homebrew:

```sh
brew install --cask gram21/tap/annowltate
```

<details>
<summary>Install the DMG by hand</summary>

1. Download `annowltate_<version>_aarch64.dmg`.
2. Open the DMG. Drag annowltate to Applications.
3. Start annowltate. Click Done when macOS shows the warning.
4. Open System Settings > Privacy & Security.
5. Scroll down. Click Open Anyway next to annowltate.
6. Confirm with your password.

If macOS reports that the app is damaged, run `xattr -dr com.apple.quarantine /Applications/annowltate.app`.

Caution: Run the `xattr` command only for a release that you downloaded from the releases page.

</details>

### Windows

1. Download `annowltate_<version>_x64-setup.exe`.
2. Run the file.
3. If Windows SmartScreen shows a warning, click More info, then Run anyway.

### Linux

Download the file for your system. For the AppImage, make the file executable and run it:

```sh
chmod +x annowltate_*.AppImage
./annowltate_*.AppImage
```

For the deb or rpm package, use your package manager.

### Update

The app checks for a new version at startup and asks before it installs it. You can turn off the check in Settings.
The deb and rpm packages do not update in the app. Install the new package yourself.

### Uninstall

| Installed with | Remove with |
|---|---|
| Homebrew | `brew uninstall --cask annowltate`. Add `--zap` to remove settings and downloaded OCR components. |
| Install script or DMG | Move `annowltate.app` to the Trash. |
| Windows installer | Settings > Apps > annowltate > Uninstall |
| deb or rpm | Your package manager |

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
