# Requirements: Platform, Save and Distribution

Supported systems, installers, saving, the close guard, updates, and the about dialog.
See the [index](index.md) for the glossary, fields, and fixtures.

---

## Systems and installers

### REQ-PLT-10: macOS
- **Description:** The application shall run on macOS 12 or later on arm64. Intel x64 is not in the release since v0.4.0.
- **Type:** Non-functional (ISO 25010: Portability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** E2E smoke run on `macos-15`, not run yet. `multipage.pdf`. Gap: no E2E smoke run exists. The `test` job in `ci.yml` runs on `macos-15` (arm64) only. `release.yml` builds arm64 on `macos-15`. The minimum version comes from `bundle.macOS.minimumSystemVersion` in `src-tauri/tauri.conf.json`. Status stays Planned until the requirement has a test citation and a source citation (`REQ-NFR-190`, checked by `make trace`).

### REQ-PLT-15: macOS application menu hide items
- **Description:** Where the application runs on macOS, the application shall show the items Hide, Hide Others, and Show All in the application menu, between Settings and Quit, with labels in the active language.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit: `src-tauri/src/menu.rs` checks the order of the items in `MENUS`. The labels `menu.hide`, `menu.hideOthers`, and `menu.showAll` exist in `en.json` and `de.json`, checked by `src/locales/locales.test.ts`. Gap: no automated test opens the native menu. Manual: open the application menu on macOS and confirm the three items.

### REQ-PLT-20: Windows
- **Description:** The application shall run on Windows 10 version 1809 or later and Windows 11 on x64 with WebView2.
- **Type:** Non-functional (ISO 25010: Portability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** E2E on `windows-latest`, not run yet. `multipage.pdf`. Gap: no E2E run exists. The `test` job in `ci.yml` runs on `windows-latest`, and `release.yml` builds `x86_64-pc-windows-msvc` there. No config key sets the Windows 10 1809 minimum. Status stays Planned until the requirement has a test citation and a source citation (`REQ-NFR-190`, checked by `make trace`).

### REQ-PLT-30: Linux
- **Description:** The application shall run on Linux x64 and arm64 with glibc 2.35 or later and WebKitGTK 4.1.
- **Type:** Non-functional (ISO 25010: Portability)
- **Priority:** MUST
- **Status:** Planned
- **Verification:** Integration on `ubuntu-22.04` and `ubuntu-24.04-arm` (`test` job in `ci.yml`). E2E on `ubuntu-24.04`, not run yet. `multipage.pdf`. Gap: no E2E run exists. Release builds for x64 and arm64 run on `ubuntu-22.04` and `ubuntu-22.04-arm` (`release.yml`). Status stays Planned until the requirement has a test citation and a source citation (`REQ-NFR-190`, checked by `make trace`).

### REQ-PLT-40: Installers
- **Description:** Each release shall provide a DMG for macOS, an NSIS installer for Windows, and AppImage, deb, and rpm packages for Linux.
- **Type:** Non-functional (ISO 25010: Portability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `scripts/ci/release.test.mjs` (bundle targets, resources, build matrix, installer suffixes). Inspection of release assets by the `check-release` step in the `checksums` job of `release.yml`.

### REQ-PLT-42: macOS install script
- **Description:** When the user runs the install script on an Apple silicon Mac, the application release shall be installed only if its checksum matches `SHA256SUMS.txt`.
- **Type:** Functional (ISO 25010: Portability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit: `scripts/ci/mac-install.test.mjs` (install from a local dmg, wrong checksum). The test runs only on Apple silicon Macs. Gap: no test downloads from GitHub.

### REQ-PLT-45: Homebrew cask
- **Description:** When a full release is published, the release process shall update the `annowltate` cask in `Gram21/homebrew-tap`.
- **Type:** Functional (ISO 25010: Portability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** Unit: `scripts/ci/mac-install.test.mjs` (cask generator). Gap: no test runs the workflow `homebrew.yml`.

### REQ-PLT-50: Self-update
- **Description:** When a newer release exists and the user agrees, the application shall download, verify the signature of, and install the update.
- **Type:** Functional (ISO 25010: Maintainability)
- **Priority:** SHOULD
- **Status:** Planned
- **Verification:** Unit: `src/platform/updater.test.ts` (check mapping, download progress, relaunch), `src/state/store.update.test.ts` (startup check, install only after a click, error states) and `src/ui/UpdateBanner.test.tsx`. Unit: `scripts/ci/release.test.mjs` (feed URL, placeholder gate, signature check on `latest.json`). Gap: no test installs a signed update. Version compare is done by `tauri-plugin-updater`. Status stays `Planned` until a signed install test exists. See [ci-cd.md](../plan/ci-cd.md).

### REQ-PLT-60: Update check opt-out
- **Description:** Where the user turns off `update_check`, the application shall make no update check at startup.
- **Type:** Non-functional (ISO 25010: Security)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `src/model/profiles.test.ts` (default on, persisted off), `src/ui/Settings.test.tsx` (checkbox writes `update_check`) and `src/state/store.update.test.ts` (startup check makes no request when off, manual check from Help still runs when off). No fixture. The manual check is outside this requirement, because the user asks for it.

## Saving

### REQ-PLT-70: Save
- **Description:** When the user runs `save`, the application shall write all edits to the source file.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration. `annotated-foreign.pdf`.

### REQ-PLT-80: Save as
- **Description:** When the user runs `saveAs`, the application shall write the document with all edits to a new file chosen in a native dialog and show that file.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `annotated-foreign.pdf`.

### REQ-PLT-90: Atomic write
- **Description:** If a save fails at any point, then the source file shall stay complete with either its old or its new content.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration with fault injection. `annotated-foreign.pdf`.

### REQ-PLT-100: Locked target file
- **Description:** If another process blocks the target file during a save, then the application shall retry for 2 s and then report the failure and keep the edits.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Integration on Windows with a held exclusive handle. `annotated-foreign.pdf`.

### REQ-PLT-110: Dirty indicator
- **Description:** While a document is dirty, the application shall mark its tab and, while that tab is active, the window title.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** SHOULD
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

### REQ-PLT-120: Close guard
- **Description:** When the user closes a dirty tab, a window with dirty tabs, or the application, the application shall ask to save, discard, or cancel for each dirty document.
- **Type:** Non-functional (ISO 25010: Reliability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** E2E. `multipage.pdf`.

## About

### REQ-PLT-130: About dialog
- **Description:** When the user runs `help.about`, the application shall show the logo, version, license GPL-3.0-only, source code link, and third-party notices.
- **Type:** Functional (ISO 25010: Functional Suitability)
- **Priority:** MUST
- **Status:** Implemented
- **Verification:** Unit: `src/ui/About.test.tsx` and `scripts/notices/notices.test.mjs`. No fixture.
- **Gap:** The E2E run did not run.

### REQ-PLT-140: Window state
- **Description:** When the user opens a window, the application shall restore the size and position of the last window.
- **Type:** Functional (ISO 25010: Usability)
- **Priority:** COULD
- **Status:** Implemented
- **Verification:** Unit: `fit_window` tests in `src-tauri/src/main.rs`. Manual: restore on a real window. No fixture.
- **Gap:** The restore on a real window is not yet checked by hand. Unit tests cover the off-screen clamp only.
