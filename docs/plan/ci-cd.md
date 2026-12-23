# CI/CD

GitHub Actions, modeled on SaiLoR `.github/workflows/ci.yml` and `release.yml`. No Zenodo job.
Items marked "planned" do not exist yet.

Workflows:

| File | Runs on | Purpose |
|---|---|---|
| `.github/workflows/ci.yml` | Push, pull request, manual run, and a call from `release.yml` | Checks code, architecture, licences, and output files |
| `.github/workflows/release.yml` | Tag `v*` and manual run | Builds installers and a draft release |
| `.github/workflows/deps.yml` | Weekly schedule and manual run | Updates npm and Cargo dependencies in a pull request |

## Principles (from SaiLoR)

| Rule | Status |
|---|---|
| Workflows only provision tools and call scripts. Each job runs a script from `scripts/ci/` or `scripts/conformance/`. | Built. Exceptions: `lint` installs `actionlint` inline. `test` runs `npm ci && npm run build` inline. |
| Developers run the same checks locally. | Partly built. `make ci` runs `web.sh`, `rust.sh`, and `test.sh`. `make lint` runs `rust.sh`. `lint.sh`, `audit.sh`, `sbom.sh`, and `arch.sh` have no `make` target (planned). |
| Pin every action by commit SHA. Comment with the tag, for example `# v7`. | Built. The `actionlint` download is pinned by SHA-256. |
| Top-level `permissions: contents: read`. Jobs add only what they need. | Built in `ci.yml` and `deps.yml`. `release.yml` sets write permissions at top level. |
| Cancel stale runs with `concurrency`. | Built in `ci.yml`. `release.yml` and `deps.yml` do not cancel runs. |
| Triggers: `push` to every branch (skipped by the `gate` job when the branch has an open, mergeable pull request), every `pull_request`, `workflow_dispatch`, `workflow_call` (used by `release.yml`). | Built. `paths-ignore` for docs-only changes is planned. |
| The header comment lists every job. | Built. The `ci.yml` header lists all seven jobs. |

## `ci.yml`

Triggers: `push` to every branch (skipped by the `gate` job when the branch has an open, mergeable pull request), `pull_request`, `workflow_dispatch`, and `workflow_call`. A push or pull request that changes only `README.md` files does not start a run. If a release tags such a commit, `release.yml` calls `ci.yml`.

A push to `dev` and a pull request from `dev` each start a run. The two runs use different concurrency groups, so neither cancels the other. The same applies to `main` today.

Permissions: `contents: read`.

Concurrency: one group per ref. A new run cancels the older run.

Secrets: none.

Job names are the job IDs in the table.

| Job | Runner | Timeout | Script | Work |
|---|---|---|---|---|
| `web` | `ubuntu-latest` | 15 min | `scripts/ci/web.sh` | Node 24 with npm cache. The script runs `npm ci`, `npm run typecheck`, `npm test` (`vitest run`), and `npm run build`. |
| `test` | `macos-15`, `windows-latest`, `ubuntu-22.04`, `ubuntu-24.04-arm` | 45 min per leg | `scripts/ci/test.sh` | Node 24 with npm cache. Runs `npm ci && npm run build`. On Linux, caches the apt `.deb` files and runs `scripts/ci/linux-deps.sh` (5 min limit). Installs Rust stable and a Rust cache. Runs `scripts/ci/test.sh`. The script runs `scripts/pdfium/fetch.sh` and `cargo test --workspace`. |
| `clippy` | `ubuntu-22.04` | 20 min | `scripts/ci/rust.sh` | Linux dependencies as in `test`. Installs Rust stable with clippy and rustfmt, and a Rust cache. Runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`. |
| `arch` | `ubuntu-latest` | 10 min | `scripts/ci/arch.sh` | Node 24 and Rust stable. The script runs `npm ci`, `node scripts/arch/c4.mjs`, and `git diff --exit-code -- docs/architecture`. |
| `conformance` | `ubuntu-latest` | 30 min | `scripts/conformance/run.sh` | Rust stable with a Rust cache. Temurin Java 17 with `setup-java`. Installs qpdf, mupdf-tools, and poppler-utils with apt. Sets `CI: true`. The script writes the save-path outputs, then runs `qpdf --check`, `mutool info`, `pdftoppm`, and veraPDF on `pdfa-*.pdf`. It runs `scripts/conformance/install-verapdf.sh` for veraPDF. The veraPDF version is pinned in `scripts/conformance/verapdf.env`. |
| `lint` | `ubuntu-latest` | 10 min | `scripts/ci/lint.sh` | Installs `actionlint` 1.7.7 and checks its SHA-256. The script runs `actionlint` on the workflows and `shellcheck -x` on every `*.sh` under `scripts/`, at any depth. |
| `audit` | `ubuntu-latest` | 15 min | `scripts/ci/audit.sh npm`, `scripts/ci/audit.sh cargo`, `scripts/ci/sbom.sh` | Node 24 and Rust stable. Installs `cargo-audit`, `cargo-deny`, and `cargo-cyclonedx`. Writes SBOMs to `$RUNNER_TEMP/sbom`. |

The release has no `x86_64-apple-darwin` build. Homebrew provides no Intel bottles, so the Tesseract install takes about 75 minutes and fails.

### Architecture check

`c4.mjs` fails on any edge that `architecture/model.yaml` does not allow. It checks crate edges and `src/` folder edges. It also checks the `@tauri-apps/*` rule. It writes `docs/architecture/c4.md`.

The `arch` job fails when `docs/architecture/` changes after the run.

`dependency-cruiser` and ESLint are not installed (planned).

### `make ci` and the CI jobs

`make ci` runs `web.sh`, `rust.sh`, and `test.sh`. `web.sh` matches the `web` job. `rust.sh` matches the `clippy` job. `test.sh` matches the `test` job.
`make ci` runs `test.sh` on the local host only. The `test` job runs it on four operating systems.
`make ci` does not run `arch.sh`, `lint.sh`, `audit.sh`, `sbom.sh`, or the `conformance` job.
`make test` runs `pdfium`, then `test.sh`, then `npm test`.
`make lint` runs `rust.sh` only.
`make arch` runs `node scripts/arch/c4.mjs`. It does not compare the files with Git.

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

## Release build matrix

`release.yml` builds four targets:

| Target | Runner | `pdfium` platform |
|---|---|---|
| `aarch64-apple-darwin` | `macos-15` | `mac-arm64` |
| `x86_64-pc-windows-msvc` | `windows-latest` | `win-x64` |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | `linux-x64` |
| `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` | `linux-arm64` |

Linux release builds use Ubuntu 22.04 for the glibc 2.35 floor (REQ-PLT-30).

## pdfium supply

1. `pdfium.lock` lists the release tag and the SHA-256 for each platform.
2. `scripts/pdfium/fetch.sh [platform]` downloads `pdfium-<platform>.tgz`. Platforms: `mac-arm64`, `linux-x64`, `linux-arm64`, `win-x64`. Without an argument, the script detects the host platform.
3. The script checks the SHA-256 from `pdfium.lock`. On mismatch it stops with exit code 1.
4. The script does not verify an attestation.
5. A `make pdfium-update TAG=chromium/NNNN` target that rewrites `pdfium.lock` is planned. Today, edit `pdfium.lock` by hand after a manual review.

OCR engine archives follow a similar path. The committed `src-tauri/ocr-components.json` has no engine hash. The `build` job runs `scripts/ocr/make-manifest.mjs`, which writes the engine SHA-256 into that file before the app build.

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

Triggers: tag `v*` and `workflow_dispatch`. The `Check version` step fails when the ref is not a tag. Start a manual run on a `v*` tag, not on a branch.

Permissions: `contents: write` at top level. Jobs `check` and `ci` narrow this (see below).

Concurrency: one group per workflow and ref. Runs are not cancelled.

Environment: `release`. Only the `build` job uses it.

Secrets: see [Secrets and environment](#secrets-and-environment).

| Job | Needs | Runner | Timeout | Work |
|---|---|---|---|---|
| `check` | none | `ubuntu-latest` | 50 min | Permissions `actions: read`, `contents: read`. Checks out `scripts/ci/wait-ci.sh` only. Runs `scripts/ci/wait-ci.sh "$GITHUB_SHA"`. Sets output `passed`. |
| `ci` | `check` | `ubuntu-latest` | Called workflow | Runs only when `check` output `passed` is not `true`. Calls `ci.yml` (`workflow_call`) on the tagged commit. |
| `release` | `check`, `ci` | `ubuntu-latest` | Default | Runs only when `check` succeeded and either `passed` is `true` and `ci` was skipped, or `ci` succeeded. Checks that the tag equals `v` plus the `package.json` version. Checks the updater public key. Finds or creates a draft release at `$GITHUB_SHA`. Stops if the release is already published. |
| `build` | `release` | 4-target matrix | Default | Runs in the `release` environment. Builds each target. See the steps below. |
| `merge-updater-json` | `release`, `build` | `ubuntu-latest` | 5 min | Permissions `contents: write`. Merges the updater fragments into `latest.json` and uploads it. |
| `check-updater-json` | `release`, `build`, `merge-updater-json` | `ubuntu-latest` | 5 min | Permissions `contents: write`. Checks `latest.json` with `check-updater.mjs feed`. |
| `checksums` | `release`, `build`, `merge-updater-json` | `ubuntu-latest` | 10 min | Permissions `contents`, `id-token`, and `attestations` `write`. Runs the checks and uploads SBOMs, `SHA256SUMS.txt`, and build provenance. |

The `build` job runs these steps for each target:

1. Install Linux dependencies with `scripts/ci/linux-deps.sh` on Linux.
2. Install Rust stable for the target, with a Rust cache.
3. Run `npm ci`.
4. Install Tesseract with Homebrew, apt, or Chocolatey.
5. Run `scripts/tesseract/vendor.sh`.
6. Upload `vendor/tesseract/tesseract-*.tar.gz` to the draft release.
7. Run `node scripts/ocr/make-manifest.mjs`.
8. Run `scripts/pdfium/fetch.sh <platform>`.
9. Run `tauri-apps/tauri-action` with `src-tauri/tauri.release.conf.json` and `uploadUpdaterJson: 'false'`. The action uploads the bundles to the draft release.
10. Run `node scripts/ci/updater-json.mjs fragment` and upload the result as the `updater-<platform>` artifact.

The `merge-updater-json` job fails when a platform is missing or a URL names no release asset. It uploads `latest.json` with `--clobber` (REQ-NFR-160).

The `checksums` job runs the `check-release` step first. The step fails when the draft lacks a `.dmg`, `-setup.exe`, `.AppImage`, `.deb`, or `.rpm` asset (REQ-PLT-40). It also fails when a `tesseract-<key>.tar.gz` asset is missing for `macos-aarch64`, `windows-x86_64`, `linux-x86_64`, or `linux-aarch64`.
Then it runs `scripts/ci/sbom.sh release-assets`, writes `SHA256SUMS.txt`, uploads the SBOMs and checksums, and runs `actions/attest-build-provenance` over `release-assets/*` (REQ-NFR-160).

The `check-updater-json` job fails when a platform has no URL or no minisign signature (REQ-NFR-160).

Warning: `check` fails the release when the newest CI run on the commit ends with any conclusion except `success`. Examples are `failure` and `timed_out`. Fix CI, then push a new tag.

Caution: `check` ignores runs that ended with `cancelled`.

Caution: If CI for the commit is still running, `check` waits up to 45 minutes for it. It does not start a second CI run.

Caution: `check` starts CI through `ci` only when no CI run appears within 2 minutes.

Caution: A manual run on a branch creates the tag `v<version>` at that commit. The version check runs only for tag runs. Run the workflow from a `v*` tag.

To test the wait step locally, run `scripts/ci/wait-ci.sh <sha>`. Set `GH_TOKEN` and `GH_REPO` first. The script also needs `gh` and `jq`.

The draft release stays a draft. A person publishes it.

### Secrets and environment

| Name | Kind | Used by | Required |
|---|---|---|---|
| `GITHUB_TOKEN` | Automatic | `release.yml` jobs, `ci.yml` | Automatic |
| `TAURI_SIGNING_PRIVATE_KEY` | Secret | `build` in `release.yml` | Yes, for a release |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Secret | `build` in `release.yml` | Yes, if the key has a password |
| `DEPS_PR_TOKEN` | Secret | `publish` in `deps.yml` | Optional. Without it, CI does not run on the weekly PR. |

Environment `release` is used by the `build` job. Add the signing secrets to the repository, or to the `release` environment.

Caution: If the `release` environment has required reviewers, approve the `build` jobs when they wait.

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
2. Set the secret `TAURI_SIGNING_PRIVATE_KEY` to the content of the private key file.
3. If the key has a password, set the secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Run `node scripts/ci/check-updater.mjs config src-tauri/tauri.conf.json`. Expect exit code 0. The `release` job runs the same check in the step `Check updater public key`.

Warning: Do not commit the private key file. Store it outside the repository.

Caution: The step `Check updater public key` in job `release` fails while `plugins.updater.pubkey` holds `REPLACE_WITH_PUBLIC_KEY`. The gate stops a release without update signatures. Set `plugins.updater.pubkey` to the content of the public key file to pass it.

Caution: The `latest` URL serves only published releases. Publish the draft to make the new `latest.json` visible to the app.

Not tested yet: No signed update has been installed by the app. REQ-PLT-50 and REQ-NFR-160 stay `Planned` until one signed release update passes that test.

Planned, not in `release.yml`:

- Check that the tag equals the `Cargo.toml` version.
- `licenses` job with `cargo about` (needs `about.toml`).
- Automatic publish of the draft release.

OS code signing (Apple notarization, Windows Authenticode) starts in M8. Until then the release notes explain the first-start warnings.

## `deps.yml`

Triggers: weekly `schedule` (cron `17 5 * * 1`, Monday 05:17 UTC) and `workflow_dispatch`.

Permissions: top level `contents: read`. Only job `publish` adds `contents: write` and `pull-requests: write`.

Concurrency: one group per workflow and ref. Runs are not cancelled.

Secrets: `DEPS_PR_TOKEN` (optional). See [Secrets and environment](#secrets-and-environment).

The workflow has two jobs. Job `update` runs package code with a read-only token and no stored credentials. Job `publish` never runs package code.

Job `update` runs on `ubuntu-latest` with a 90 min timeout. It installs Linux dependencies (5 min limit), Rust stable with a Rust cache, `cargo-audit`, `cargo-deny`, and `cargo-edit`. Then it runs `scripts/ci/deps.sh` and uploads the changed manifests as artifact `dependency-update`.

Job `publish` runs only if the artifact exists. It downloads the artifact into a temporary directory. `scripts/ci/check-dependency-update.mjs` must accept it. Then job `publish` copies the files into the workspace, runs `node scripts/notices/generate.mjs`, and opens the PR.

`scripts/ci/deps.sh` does these steps:

| Step | Work |
|---|---|
| Baseline | Save the manifests, lock files, and audit JSON. Failed audits do not stop the run. |
| npm update | Try all updates including major versions. Use `npm-check-updates --cooldown 7` and `npm install --before` so that only versions at least 7 days old are used. If a step fails, retry with minor and patch updates only. If that fails, restore the files and run `npm ci`. |
| cargo update | Try `cargo upgrade --incompatible` and `cargo update`. Then run `scripts/pdfium/fetch.sh`, `scripts/ci/rust.sh`, `cargo test --workspace`, `scripts/ci/audit.sh cargo`, and `scripts/ci/arch.sh`. If a step fails, retry with `cargo update` only. If that fails, restore the files. |
| Web check | For npm, run `scripts/ci/web.sh` and `scripts/ci/audit.sh npm` after each attempt. |
| Summary | `scripts/ci/deps-summary.mjs` writes `pr-body.md`. The script adds an "Update scope" section that lists applied and dropped updates. |

`scripts/ci/check-dependency-update.mjs` accepts only these changes:

- Files: `package.json`, `package-lock.json`, `Cargo.lock`, `Cargo.toml`, `crates/*/Cargo.toml`, `src-tauri/Cargo.toml`, and `pr-body.md`.
- npm: version specs only. Lock entries come from `registry.npmjs.org` and carry a sha512 hash.
- Cargo manifests: only version numbers change.
- `Cargo.lock`: no new source. Each registry package has a checksum.

Then `peter-evans/create-pull-request` commits these files and `src/model/third-party-notices.json` to branch `chore/weekly-deps`. The commit message and PR title are `chore: update npm and cargo dependencies`. The branch is kept after merge (`delete-branch: false`).

Warning: A PR made with the default `GITHUB_TOKEN` does not start CI. Set the secret `DEPS_PR_TOKEN` to start CI on the PR.

Caution: cargo has no release age filter. The 7 day cooldown applies to npm only.

Caution: The workflow does not check that Tauri JS packages and Tauri crates have matching versions. It does not run `tauri build`. Check both in the PR.

Caution: If typecheck, tests, build, or `npm audit` fails after the npm update, the npm update is dropped. Fix that advisory by hand.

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
| `ci` | `scripts/ci/web.sh`, `scripts/ci/rust.sh`, `scripts/ci/test.sh`. It does not run `lint.sh`, `audit.sh`, `arch.sh`, or the conformance checks. |
| `arch` | `node scripts/arch/c4.mjs`. It checks crate edges, frontend folder edges, and the `@tauri-apps/*` rule. It regenerates `docs/architecture/c4.md`. |
| `fixtures-check` | `cd fixtures && shasum -a 256 -c SHA256SUMS` |
| `notices` | `node scripts/notices/generate.mjs` (regenerate the third-party notices) |
| `trace` | `node scripts/ci/req-trace.mjs` (list Implemented requirements without a citation) |
| `setup` | Install graphify hooks if `graphify` is on `PATH` |
| `graph` | `graphify update .` |

Planned targets: `check`, `ci-<job>`, `fixtures` (regenerate files), `golden-update`, `pdfium-update TAG=...`. `setup` does not run `npm ci` or fetch pdfium today.
