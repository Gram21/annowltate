---
type: operations
title: Build, CI and Release
description: Makefile targets, pinned pdfium and Tesseract vendoring, the CI jobs, the weekly dependency update workflow and the tag-driven release with signed updater feed, SBOMs and attestation.
tags: [build, ci, release, makefile, pdfium, tesseract, github-actions, updater]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-164e2da859b5277df81c7d94
    resource: repo://.github/workflows/ci.yml
  - id: openwiki-source-9a8166d5a808efff2483b76f
    resource: repo://.github/workflows/deps.yml
  - id: openwiki-source-4d1d392666be6dfdd7a91a2e
    resource: repo://.github/workflows/release.yml
  - id: openwiki-source-012f2c78e3b1446dfc35803f
    resource: repo://Makefile
  - id: openwiki-source-95025fc920c59c3e571ecd7e
    resource: repo://scripts/ci/arch.sh
  - id: openwiki-source-617d242e7230f3f72d5a6fe3
    resource: repo://scripts/ci/deps.sh
  - id: openwiki-source-d6ccd3ef1d8756d39cfce96d
    resource: repo://scripts/pdfium/fetch.sh
  - id: openwiki-source-1885b3a3e6bb79b9a829c584
    resource: repo://scripts/tesseract/vendor.sh
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Build, CI and Release

Run `make help` for the target list.

## Local targets

| Target | Does |
|---|---|
| `make install` | `npm ci`. |
| `make pdfium` | `scripts/pdfium/fetch.sh`. Downloads the pinned pdfium build. |
| `make dev` | Fetches pdfium, then `npx tauri dev` with `src-tauri/tauri.dev.conf.json`. |
| `make build` | Fetches pdfium, then `npx tauri build`. |
| `make test` | Fetches pdfium, runs `scripts/ci/test.sh` and `npm test`. |
| `make lint` | `scripts/ci/rust.sh`: `cargo fmt --check` and `cargo clippy --workspace --all-targets -D warnings`. |
| `make arch` | `node scripts/arch/c4.mjs`: checks the layer rules and regenerates the diagrams. |
| `make ci` | `web.sh`, `rust.sh` and `test.sh`. |
| `make tesseract` | `scripts/tesseract/vendor.sh`. |
| `make trace` | `scripts/ci/req-trace.mjs`: lists Implemented requirements with no code or test citation. |
| `make fixtures-check`, `make notices` | Verify fixture hashes. Regenerate third-party notices. |

Warning: `make ci` does not run the architecture check, `lint.sh`, the audits or the conformance suite. Its help text says so. Run `make arch` after dependency changes. CI runs those checks as separate jobs.

## Vendored binaries

**pdfium.** `pdfium.lock` pins a tag of `bblanchon/pdfium-binaries` and a SHA-256 per platform (`mac-arm64`, `mac-x64`, `linux-x64`, `linux-arm64`, `win-x64`). `fetch.sh` downloads the archive, compares the hash and fails on a mismatch. It extracts to `vendor/pdfium/<platform>/` and copies the libraries to `vendor/pdfium/current/`. A `.ok` marker with the hash skips repeat downloads.

<!-- openwiki: broken internal link [/openwiki/workflows/ocr-and-components.md] link "/openwiki/workflows/ocr-and-components.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/architecture/watch-and-persistence.md] link "/openwiki/architecture/watch-and-persistence.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
**Tesseract.** The app does not bundle Tesseract. `vendor.sh` builds a `tesseract-<key>.tar.gz` with `bin/` and `lib/` from a Tesseract that the release job installs. On macOS it rewrites libraries with `dylibbundler`. On Linux it copies shared libraries and sets the rpath with `patchelf`. On Windows it copies the DLLs. The release uploads the archives, and `scripts/ocr/make-manifest.mjs` pins their hashes in the OCR manifest that the app reads. See [OCR and Components](/openwiki/workflows/ocr-and-components.md) and [File Access, Settings and Watching](/openwiki/architecture/watch-and-persistence.md) for the install checks.

## CI (`.github/workflows/ci.yml`)

CI runs on pushes to `main`, `dev` and `release/**`, on pull requests, and as a reusable workflow. New runs cancel older runs of the same ref. Permissions are read-only. Third-party actions are pinned by commit hash. Jobs:

- `web`: `scripts/ci/web.sh` (install, typecheck, unit tests, build).
- Rust job on a matrix of operating systems: frontend build, Linux dependencies, `rust.sh`, `test.sh`.
- `arch`: `scripts/ci/arch.sh` regenerates the diagrams and fails on a `git diff` in `docs/architecture`. `make arch` alone does not check that diff.
- `conformance`: `scripts/conformance/run.sh` with Java, qpdf, mupdf-tools and poppler-utils.
- `lint`: `actionlint` and `scripts/ci/lint.sh`.
- Audit job: `audit.sh` for npm and cargo, and `sbom.sh`.

## Weekly dependency update (`deps.yml`)

A cron job runs on Mondays. Two jobs split trust:

1. `update` runs `scripts/ci/deps.sh`. It audits, tries all updates including majors and then minor and patch only, and keeps an update only when its checks pass. npm versions must be at least 7 days old. It uploads the changed files as an artifact.
2. `publish` runs only if something changed. It downloads the artifact into a separate folder, runs `check-dependency-update.mjs` to confirm the change is versions only, copies the files in, regenerates third-party notices and opens a pull request on `chore/weekly-deps`. A `DEPS_PR_TOKEN` secret lets CI start on that pull request.

The package code runs in `update` with no write permission. `publish` has write permission and runs no package code.

## Release (`release.yml`)

A `v*` tag starts the release.

1. `check` waits for the CI run on the tagged commit. A `ci` job runs CI if none appears.
2. `release` verifies the version and the updater public key in `tauri.conf.json`. It finds or creates a draft GitHub release.
3. `build` runs on macOS arm64, Windows x64, Linux x64 and Linux arm64. It builds the Tesseract archive, uploads it, pins it in the OCR manifest, fetches pdfium for the target and runs the Tauri build with the updater signing key. It writes an updater fragment per platform.
4. `merge-updater-json` merges the fragments into `latest.json` (`scripts/ci/updater-json.mjs`). `check-updater-json` validates the feed with `check-updater.mjs`.
5. `checksums` checks that installer assets (`.dmg`, `-setup.exe`, `.AppImage`, `.deb`, `.rpm`) and all four Tesseract archives exist. It then uploads CycloneDX SBOMs and `SHA256SUMS.txt` and attests build provenance.

The release stays a draft. A person replaces the release notes and publishes it.

## Related

<!-- openwiki: broken internal link [/openwiki/testing/testing-and-requirements.md] link "/openwiki/testing/testing-and-requirements.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
[Testing and Requirements](/openwiki/testing/testing-and-requirements.md) covers what `test.sh` and the conformance suite check.
