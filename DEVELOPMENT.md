# Development

This file explains how to build, test, and change annowltate.
For what the app does, read [README.md](README.md).
For how to report issues and send changes, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Prerequisites

| Tool | Version | Use |
|---|---|---|
| Rust | Stable | Build and test the Rust workspace. |
| Node.js | 24 | Build and test the React frontend. |
| Tauri 2 prerequisites | See [v2.tauri.app](https://v2.tauri.app/start/prerequisites/) | Build the desktop app. |
| Tesseract CLI | Any | Only for `make tesseract`. |
| dylibbundler | Any | Only for `make tesseract` on macOS. |
| patchelf | Any | Only for `make tesseract` on Linux. |
| Java 17 | 17 | Only for the veraPDF install. |
| qpdf, mutool, pdftoppm | Any | Conformance scripts. Local runs skip them when missing. |
| Ghostscript | Any | Optional. Only for the external PDF/A converter in the app. |
| uv | Any | Optional. Only for `make setup` (graphify hooks). |

Caution: `make tesseract` needs the tools above. Run it only when you change the OCR engine archive.

## Build and run

Run `make help` to list the targets. The main targets are:

| Target | What it does |
|---|---|
| `make install` | Install Node packages with `npm ci`. |
| `make pdfium` | Download the pinned pdfium build from `pdfium.lock`. |
| `make dev` | Start the desktop app with hot reload. |
| `make build` | Build the release installer for this system. |
| `make tesseract` | Build the Tesseract engine archive in `vendor/tesseract/`. |
| `make test` | Run Rust and frontend unit tests. |
| `make lint` | Run rustfmt and clippy. |
| `make arch` | Check the architecture rules and regenerate the diagrams. |
| `make ci` | Run the frontend, Rust lint, and Rust test checks. |
| `make fixtures-check` | Verify the fixture hashes in `fixtures/SHA256SUMS`. |
| `make notices` | Regenerate the third-party notices from `Cargo.lock` and `package-lock.json`. |
| `make trace` | List implemented requirements without an implementation or test citation. |
| `make graph` | Rebuild the code graph with graphify. |

Start with `make install`, then `make dev`.

## Repository layout

| Path | Content |
|---|---|
| `crates/domain` | Entities, use cases, and port traits. No adapters. |
| `crates/pdf` | PDF engine adapter (pdfium-render and lopdf). |
| `crates/watch` | The only crate that accesses files. Settings, live reload, and OCR component store. |
| `crates/ocr` | Tesseract adapter. |
| `crates/synctex` | SyncTeX adapter. |
| `src-tauri` | Desktop app (package `annowltate`). Tauri setup, IPC, menu, and wiring. |
| `src/model` | Frontend types, schemas, and pure functions. |
| `src/platform` | Frontend IPC calls. The only code that imports `@tauri-apps/*`. |
| `src/state` | Frontend stores (zustand). |
| `src/ui` | React components. |
| `src/locales` | English and German interface text. |
| `docs/requirements` | Requirements with IDs and status. |
| `docs/plan` | Architecture, testing, CI/CD, and roadmap. |
| `docs/architecture` | Generated diagrams. Do not edit by hand. |
| `scripts` | Build, CI, conformance, and architecture scripts. |
| `fixtures` | PDF test files and their hashes. |
| `architecture/model.yaml` | Allowed crate and frontend import edges. |

## Architecture rules

The full rules are in [docs/plan/architecture.md](docs/plan/architecture.md), sections 1 and 12. The main rules are:

- Dependencies point inward. Adapters depend on `annowltate-domain`. The domain depends on no adapter.
- Only `annowltate-watch` accesses files directly. `clippy.toml` disallows `std::fs` and `File` calls elsewhere.
- The frontend layers are `ui`, `state`, `platform`, and `model`. Each layer imports only the layers that the table in `architecture.md` lists.
- Only `src/platform` imports `@tauri-apps/*`.

Run `make arch` after you change a dependency or an import. The command checks the rules and regenerates `docs/architecture/c4.md`. The `arch` CI job fails when the committed diagrams differ from the generated ones. Commit the regenerated file with your change.

## Tests

| Command | Runs |
|---|---|
| `npm test` | Frontend unit tests with vitest. |
| `npm run typecheck` | TypeScript check without output. |
| `cargo test --workspace` | Rust unit and integration tests. `make test` runs it after `make pdfium`. |
| `make lint` | `cargo fmt --check` and `cargo clippy -D warnings`. |
| `scripts/conformance/install-verapdf.sh` | Install the pinned veraPDF. It needs Java. |
| `scripts/verapdf-check.sh` | Run veraPDF on the fixture conversions by hand. |

Integration tests use the real pdfium binary and real files in `fixtures/`. The OCR integration test uses Tesseract only when `ANNOWLTATE_OCR_DIR` points to a component folder. Performance tests are ignored tests in `crates/pdf/tests/perf.rs`. Run them by hand on the reference machine.

Before you push, run `make ci`. Run `make arch` after a dependency change. `make ci` does not run `arch.sh`, `lint.sh`, `audit.sh`, `sbom.sh`, or the conformance job. See [ci-cd.md](docs/plan/ci-cd.md#make-ci-and-the-ci-jobs).

For the test levels, the fixture corpus, and the pinned veraPDF, read [docs/plan/testing.md](docs/plan/testing.md).

## Requirements

Requirements are in [docs/requirements/](docs/requirements/index.md). Each requirement has an ID in the form `REQ-<AREA>-<N>`, for example `REQ-VIW-390`.

To add or change a requirement:

1. Use the next free number in the area file. Do not reuse or renumber a published ID.
2. Set `Status` to `Planned` for a new requirement.
3. Set `Status` to `Implemented` when the code and the tests exist.
4. Update the counts in [index.md](docs/requirements/index.md#coverage-summary) in the same commit.

Cite the ID in every test that checks the requirement. Put the ID at the start of the test name, for example `REQ-CFG-210 groups the settings in sections`. Rust code can cite the ID in a `///` comment.

The `nfr.test.mjs` check fails CI when a `MUST` requirement has no test citation (`REQ-NFR-190`). Run `make trace` to see all gaps.

## Localization

- Interface text lives in `src/locales/en.json` and `src/locales/de.json`.
- Every key must exist in both files. Every value must be non-empty.
- Placeholders such as `{count}` must match in both files.
- German text may equal English text only for terms in the allowlist in `src/locales/locales.test.ts`.
- `src/locales/locales.test.ts` checks these rules. Run `npm test` after you change a locale.
- To add a language, follow [docs/translations.md](docs/translations.md).

## CI, release, and dependencies

| Workflow | Trigger | Content |
|---|---|---|
| `.github/workflows/ci.yml` | Push to any branch without an open pull request, pull request, manual run | Jobs `web`, `test`, `arch`, `conformance`, `lint`, and `audit`. Each job calls a script in `scripts/`. |
| `.github/workflows/release.yml` | Tag `v*`, manual run | Builds the installers and a draft release. Runs the CI workflow as a gate. |
| `.github/workflows/deps.yml` | Schedule and manual run | Weekly dependency update. Runs the checks, then opens a PR. |

Read [docs/plan/ci-cd.md](docs/plan/ci-cd.md) for each job, the secrets, and the updater. Read [docs/release-checklist.md](docs/release-checklist.md) before you publish a release.

Caution: A release needs the secret `TAURI_SIGNING_PRIVATE_KEY` for updater signatures. Do not commit the private key.

Dependency changes need these steps:

1. Run `make arch`.
2. Run `make notices` when `Cargo.lock` or `package-lock.json` changes.
3. Check the license gate in [ci-cd.md](docs/plan/ci-cd.md#license-gate).

Caution: The weekly update also raises major versions. Read the PR body for the applied and dropped updates.

## Commits and pull requests

- Use Conventional Commits. Use prefixes such as `feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `chore:`, and `ci:`.
- Keep each commit to one change.
- Do not add attribution or co-author trailers to commits or pull request text.
- Do not commit local files such as `WRITING_STYLE.md` or `REVIEW_GUIDE.md`.
- Run `make ci` and `make arch` before you open a pull request.
