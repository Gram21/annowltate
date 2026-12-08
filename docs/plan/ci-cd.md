# CI/CD

GitHub Actions, modeled on SaiLoR `.github/workflows/ci.yml` and `release.yml`. No Zenodo job.
Items marked "planned" do not exist yet.

## Principles (from SaiLoR)

| Rule | Status |
|---|---|
| Workflows only provision tools and call scripts. Each job runs `scripts/ci/<job>.sh`. | Built. `ci.yml` installs `actionlint` inline in `lint`. `rust` and `test` run `npm ci && npm run build` inline. |
| Developers run the same checks locally. | Partly built. `make ci` runs `web.sh`, `rust.sh`, and `test.sh`. `make lint` runs `rust.sh`. `lint.sh`, `audit.sh`, and `arch.sh` have no `make ci-<job>` target (planned). |
| Pin every action by commit SHA. Comment with the tag, for example `# v7`. | Built. The `actionlint` download is pinned by SHA-256. |
| Top-level `permissions: contents: read`. Jobs add only what they need. | Built in `ci.yml`. |
| Cancel stale runs with `concurrency`. | Built in `ci.yml`. `release.yml` does not cancel runs. |
| Triggers: `push` to `main` and `release/**`, every `pull_request`, `workflow_dispatch`, `workflow_call` (used by `release.yml`). | Built. `paths-ignore` for docs-only changes is planned. |
| The header comment lists every job. | Built. The `ci.yml` header lists all seven jobs. |

## `ci.yml` jobs

| Job | Runner | Script | Checks |
|---|---|---|---|
| `web` | `ubuntu-latest` | `scripts/ci/web.sh` | `npm ci`, `npm run typecheck`, `npm test` (`vitest run`), `npm run build` |
| `rust` | `ubuntu-latest` | `scripts/ci/rust.sh` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`. Runs after `npm ci && npm run build`. |
| `test` | `macos-15`, `windows-latest`, `ubuntu-22.04`, `ubuntu-24.04-arm` | `scripts/ci/test.sh` | `scripts/pdfium/fetch.sh`, then `cargo test --workspace` |
| `arch` | `ubuntu-latest` | `scripts/ci/arch.sh` | `npm ci`, `node scripts/arch/c4.mjs`, then `git diff --exit-code -- docs/architecture` |
| `lint` | `ubuntu-latest` | `scripts/ci/lint.sh` | `actionlint`, `shellcheck` |
| `audit` | `ubuntu-latest` | `scripts/ci/audit.sh` and `scripts/ci/sbom.sh` | `npm audit --omit=dev --audit-level=high`, `cargo audit && cargo deny check`, CycloneDX SBOMs written to a temporary folder |
| `conformance` | `ubuntu-latest` | `scripts/conformance/run.sh` | Writes the save-path outputs, then runs `qpdf --check`, `mutool info`, `pdftoppm`, and veraPDF on `pdfa-*.pdf`. The job installs qpdf, mupdf-tools, and poppler-utils with apt and Java 17 with `setup-java`. veraPDF is the version pinned in `scripts/conformance/verapdf.env`. |

The `test` job does not cover `x86_64-apple-darwin`. `c4.mjs` fails on any edge that `architecture/model.yaml` does not allow. This covers crate edges and `src/` folder edges. It also checks the `@tauri-apps/*` rule. The `arch` job fails when the diagram files are not current. `dependency-cruiser` and ESLint are not installed (planned).

### `make ci` and the CI jobs

`make ci` runs `web.sh`, `rust.sh`, and `test.sh`. These scripts match the `web`, `rust`, and `test` jobs.
`make ci` runs `test.sh` on the local host only. The `test` job runs it on 4 operating systems.
`make ci` does not run `arch.sh`, `lint.sh`, `audit.sh`, `sbom.sh`, or the `conformance` job.
`make test` runs `test.sh` and then `npm test`. `make lint` runs `rust.sh` only.
`make arch` checks the crate and frontend layer rules, then writes the diagram files. It does not compare the files with Git.
`scripts/ci/arch.sh` runs `make arch` steps after `npm ci`. It then fails if the diagram files differ from the committed copies.

Planned jobs:

| Job | Planned work |
|---|---|
| `integration` | 5-target matrix, `cargo test --workspace --test '*'`, live reload tests |
| `trace` | Convert requirements, run OpenFastTrace 4.11.0 (JAR pinned by SHA-256), upload report |
| `fixtures` | Compare fixtures with `fixtures/SHA256SUMS`. Use `make fixtures-check` until the job exists. |
| `outputs` | `qpdf --check`, veraPDF (`verapdf/cli` image pinned by digest), redaction byte search on test outputs |
| `conformance` (extension) | Round-trip matrix of [testing.md](testing.md#annotation-conformance) with `mutool`, `pdftoppm`, pdf.js, `qpdf --json`. The job already runs the output checks. |
| `tauri-build` | Debug bundle per target. Report installer size. |
| `e2e`, `e2e-macos` | WebdriverIO with `tauri-driver`. Probe smoke build on macOS. |
| `fuzz` | Weekly `schedule`, 5 minutes `cargo fuzz` |
| `npm` license check | Check npm licenses against the same allow list as `deny.toml` |

5-target matrix, used by `release.yml`:

| Target | Runner |
|---|---|
| `aarch64-apple-darwin` | `macos-15` |
| `x86_64-apple-darwin` | `macos-15` (cross build) |
| `x86_64-pc-windows-msvc` | `windows-latest` |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` |
| `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` |

Linux release builds use Ubuntu 22.04 for the glibc 2.35 floor (REQ-PLT-30).

## pdfium supply

1. `pdfium.lock` lists release tag, asset name, and SHA-256 per target.
2. `scripts/pdfium/fetch.sh [target]` downloads the asset. Without `target`, the script detects the host platform.
3. The script checks the SHA-256 from `pdfium.lock`. On mismatch it stops with exit code 1.
4. The script runs `gh attestation verify --repo bblanchon/pdfium-binaries` if `gh` is present. CI always has `gh`.
5. A `make pdfium-update TAG=chromium/NNNN` target that rewrites `pdfium.lock` is planned. Today, edit `pdfium.lock` by hand after a manual review.

The same pattern applies to OCR components. Their pins are in `src-tauri/ocr-components.json`.

## License gate

`deny.toml` has the allow list below. Each license is compatible with GPL-3.0-only. `cargo deny check` runs in the `audit` job.

| SPDX | Note |
|---|---|
| `MIT`, `ISC`, `BSD-2-Clause`, `BSD-3-Clause`, `0BSD`, `Zlib`, `BSL-1.0`, `OpenSSL` | Permissive |
| `Apache-2.0`, `Apache-2.0 WITH LLVM-exception` | Compatible with GPLv3, not with GPLv2 |
| `CC0-1.0`, `Unicode-3.0`, `Unicode-DFS-2016`, `CDLA-Permissive-2.0` | |
| `MPL-2.0` | Compatible unless marked "Incompatible With Secondary Licenses" |
| `GPL-3.0-only`, `GPL-3.0-or-later` | |

Not allowed: every license that is not in the list.
CI-only tools run as separate processes in CI jobs. They are not dependencies, not linked, and not shipped, so the gate does not apply to them.

Planned:

- `about.toml` and `cargo about` (the file does not exist). List native parts outside Cargo by hand: PDFium and its third-party code, Tesseract, Leptonica, tessdata, ICC profile, fonts.
- `[bans]` rules. Today `deny.toml` sets only `multiple-versions = "warn"`. Planned rules: `tauri` and `tauri-*` only in `src-tauri`, `pdfium-render` only in `annowltate-pdf`.

## `release.yml`

Trigger: tag `v*` or `workflow_dispatch`. Steps follow SaiLoR without the `zenodo` job.

| Job | Work |
|---|---|
| `check` | Check out `scripts/ci/wait-ci.sh` only. Run it with `$GITHUB_SHA`. It waits for the newest non-cancelled `ci.yml` run on the commit. It waits up to 45 minutes. Output `passed` is `true` when that run succeeded. Output `passed` is `false` when no run appears within 2 minutes. Needs `actions: read`. |
| `ci` | Call `ci.yml` (`workflow_call`) on the tagged commit. Runs only when `check` outputs `passed=false`. |
| `release` | Runs only when `check` passed and `ci` succeeded or was skipped. Does not run when `ci` failed. Check that the tag equals `v` plus the `package.json` version. Check the updater public key. Find or create a draft release. Stop if the release is already published. |
| `build` | 5-target matrix. Builds run in parallel. Install Tesseract, run `scripts/tesseract/vendor.sh` and `scripts/pdfium/fetch.sh`. Upload the Tesseract archive, run `scripts/ocr/make-manifest.mjs`, then `tauri-action` with the release config, the signing secrets and `uploadUpdaterJson: 'false'`. Upload bundles to the draft release. Write the platform's updater entry with `scripts/ci/updater-json.mjs fragment` and upload it as the `updater-<platform>` workflow artifact. |
| `merge-updater-json` | Run after all `build` jobs pass. Download the `updater-*` artifacts. Run `scripts/ci/updater-json.mjs merge`. Fail when a platform is missing or a URL names no release asset. Upload `latest.json` to the draft release with `--clobber` (REQ-NFR-160). |
| `checksums` | Run the `check-release` step: fail if the draft lacks a `.dmg`, `-setup.exe`, `.AppImage`, `.deb`, or `.rpm` asset (REQ-PLT-40). Run `scripts/ci/sbom.sh`. Write `SHA256SUMS.txt`. Upload the SBOMs and `SHA256SUMS.txt`. Run `actions/attest-build-provenance` over `release-assets/*` (REQ-NFR-160). |
| `check-updater-json` | Download `latest.json` from the draft. Run `check-updater.mjs feed`. Fail when a platform has no URL or no minisign signature (REQ-NFR-160). |

Warning: `check` fails the release when the CI run on the commit ends with `failure`, `cancelled`, or `timed_out`. Fix CI, then push a new tag.

Caution: If CI for the commit is still running, `check` waits for it. It does not start a second CI run.

Caution: `check` runs CI only when no run appears within 2 minutes.

To test the wait step locally, run `scripts/ci/wait-ci.sh <sha>`. Set `GH_TOKEN` and `GH_REPO` first.

The draft release stays a draft. A person publishes it.

### Updater

The app checks for updates through `tauri-plugin-updater`. The feed is `https://github.com/Gram21/annowltate/releases/latest/download/latest.json`.

Built:

| Item | Where |
|---|---|
| Plugins `tauri-plugin-updater` and `tauri-plugin-process` | `src-tauri/Cargo.toml`, `src-tauri/src/main.rs` |
| Permissions `updater:default` and `process:allow-restart` | `src-tauri/capabilities/default.json` |
| Feed URL and public key field | `src-tauri/tauri.conf.json` |
| Updater artifacts in release builds only | `src-tauri/tauri.release.conf.json` |
| Public key gate | `release.yml`, job `release`, step `Check updater public key` |
| Signing secrets and release config | `release.yml`, job `build` |
| Signature check on `latest.json` | `release.yml`, job `check-updater-json` |
| Gate logic and tests | `scripts/ci/check-updater.mjs`, `scripts/ci/updater-json.mjs`, `scripts/ci/release.test.mjs`, `scripts/ci/updater-json.test.mjs` |

The app behaves as follows:

- At start, the app checks for a release only when `update_check` is on. A failed check stays silent.
- The Help menu and the Settings dialog run a manual check. A failed manual check shows an error.
- The app downloads and installs an update only after the user selects Install.
- The Windows entry in `latest.json` uses the NSIS installer when a NSIS signature exists (`scripts/ci/updater-json.mjs`).

The maintainer must do these steps before a release can pass:

1. Generate a key pair outside the repository: `npx tauri signer generate -w <path-outside-repo>`.
2. Set the repository secret `TAURI_SIGNING_PRIVATE_KEY` to the content of the private key file.
3. If the key has a password, set the repository secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Replace `REPLACE_WITH_PUBLIC_KEY` in `src-tauri/tauri.conf.json` with the content of the public key file.

Warning: Do not commit the private key file. Store it outside the repository.

Caution: The `release` job fails while `REPLACE_WITH_PUBLIC_KEY` remains in `tauri.conf.json`. This stops a release without update signatures.

Caution: The `latest` URL serves only published releases. Publish the draft to make the new `latest.json` visible to the app.

Not tested yet: No signed update has been installed by the app. REQ-PLT-50 and REQ-NFR-160 stay `Planned` until one signed release update passes that test.

Planned, not in `release.yml`:

- Check that the tag equals the `Cargo.toml` version.
- `licenses` job with `cargo about` (needs `about.toml`).
- Automatic publish of the draft release.

OS code signing (Apple notarization, Windows Authenticode) starts in M8. Until then the release notes explain the first-start warnings.

## `deps.yml`

Trigger: weekly `schedule` (Monday 05:17 UTC) or `workflow_dispatch`. The job `update` runs `scripts/ci/deps.sh`.

| Step | Work |
|---|---|
| Baseline audit | Save `npm audit --omit=dev` and `cargo audit` JSON. The step does not fail the run. |
| npm update | Run `npm update`, `scripts/ci/web.sh`, and `scripts/ci/audit.sh npm`. Restore `package-lock.json` if any step fails. |
| cargo update | Run `cargo update`, `cargo check --workspace`, and `scripts/ci/audit.sh cargo`. Restore `Cargo.lock` if any step fails. |
| PR | `scripts/ci/deps-summary.mjs` writes the PR body. `peter-evans/create-pull-request` updates branch `chore/weekly-deps`. |

Warning: A PR made with the default `GITHUB_TOKEN` does not start CI. Set the secret `DEPS_PR_TOKEN` to a token with contents and pull-requests write. Then CI runs on the PR.

Caution: `npm update` keeps the version ranges in `package.json`. Fixes outside a range need a manual edit.

Caution: If `npm audit` still fails after the update, the npm update is dropped. Fix that advisory by hand.

## Makefile

`make help` lists all targets.

| Target | Action |
|---|---|
| `install` | `npm ci` |
| `pdfium` | `scripts/pdfium/fetch.sh` |
| `tesseract` | `scripts/tesseract/vendor.sh` (engine archive into `vendor/tesseract/`) |
| `dev` | `pdfium`, then `npx tauri dev` |
| `build` | `pdfium`, then `npx tauri build` |
| `test` | `pdfium`, `scripts/ci/test.sh`, `npm test` |
| `lint` | `scripts/ci/rust.sh` (rustfmt and clippy) |
| `ci` | `scripts/ci/web.sh`, `scripts/ci/rust.sh`, `scripts/ci/test.sh`. It does not run `lint.sh`, `audit.sh`, or `arch.sh`. |
| `arch` | `node scripts/arch/c4.mjs` (regenerate `docs/architecture/c4.md`). It checks crate edges, not frontend layers. |
| `fixtures-check` | `shasum -a 256 -c fixtures/SHA256SUMS` |
| `setup` | Install graphify hooks if `graphify` is on `PATH` |
| `graph` | `graphify update .` |

Planned targets: `check`, `ci-<job>`, `fixtures` (regenerate files), `golden-update`, `pdfium-update TAG=...`. `setup` does not run `npm ci` or fetch pdfium today.
