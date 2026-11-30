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
| Triggers: `push` to `main` and `release/**`, every `pull_request`, `workflow_dispatch`. | Built. `paths-ignore` for docs-only changes is planned. |
| The header comment lists every job. | Built. The `ci.yml` header lists all seven jobs. |

## `ci.yml` jobs

| Job | Runner | Script | Checks |
|---|---|---|---|
| `web` | `ubuntu-latest` | `scripts/ci/web.sh` | `npm ci`, `npm run typecheck`, `npm test` (`vitest run`), `npm run build` |
| `rust` | `ubuntu-latest` | `scripts/ci/rust.sh` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`. Runs after `npm ci && npm run build`. |
| `test` | `macos-15`, `windows-latest`, `ubuntu-22.04`, `ubuntu-24.04-arm` | `scripts/ci/test.sh` | `scripts/pdfium/fetch.sh`, then `cargo test --workspace` |
| `arch` | `ubuntu-latest` | `scripts/ci/arch.sh` | `node scripts/arch/c4.mjs`, then `git diff --exit-code -- docs/architecture` |
| `lint` | `ubuntu-latest` | `scripts/ci/lint.sh` | `actionlint`, `shellcheck` |
| `audit` | `ubuntu-latest` | `scripts/ci/audit.sh` and `scripts/ci/sbom.sh` | `npm audit --omit=dev --audit-level=high`, `cargo audit && cargo deny check`, CycloneDX SBOMs written to a temporary folder |
| `conformance` | `ubuntu-latest` | `scripts/conformance/run.sh` | Writes the save-path outputs, then runs `qpdf --check`, `mutool info`, `pdftoppm`, and veraPDF on `pdfa-*.pdf`. The job installs qpdf, mupdf-tools, and poppler-utils with apt and Java 17 with `setup-java`. veraPDF is the version pinned in `scripts/conformance/verapdf.env`. |

The `test` job does not cover `x86_64-apple-darwin`. `c4.mjs` fails on a crate edge that `architecture/model.yaml` does not allow. The `arch` job also fails when the diagram files are not current. The same script checks the frontend layers and the `@tauri-apps/*` rule. `dependency-cruiser` and ESLint are not installed (planned).

### `make ci` and the CI jobs

`make ci` runs `web.sh`, `rust.sh`, and `test.sh`. These scripts match the `web`, `rust`, and `test` jobs.
`make ci` runs `test.sh` on the local host only. The `test` job runs it on 4 operating systems.
`make ci` does not run `arch.sh`, `lint.sh`, `audit.sh`, or `sbom.sh`. Run `scripts/ci/arch.sh` or `make arch` to check the architecture.
`make test` runs `test.sh` and then `npm test`. `make lint` runs `rust.sh` only.
`make arch` writes the diagram files. The `arch` job fails if that write changes a committed file.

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

The same pattern applies to tessdata files (`tessdata.lock`).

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
| `release` | Check that the tag equals `v` plus the `package.json` version. Find or create a draft release. Stop if the release is already published. |
| `build` | 5-target matrix. Install Tesseract, run `scripts/tesseract/vendor.sh` and `scripts/pdfium/fetch.sh`, then `tauri-action`. Upload bundles to the draft release. |
| `checksums` | Run the `check-release` step: fail if the draft lacks a `.dmg`, `-setup.exe`, `.AppImage`, `.deb`, or `.rpm` asset (REQ-PLT-40). Run `scripts/ci/sbom.sh`. Write `SHA256SUMS.txt`. Upload the SBOMs and `SHA256SUMS.txt`. Run `actions/attest-build-provenance` over `assets/*` (REQ-NFR-160). |

The draft release stays a draft. A person publishes it.

Planned, not in `release.yml`:

- Check that the tag equals the `Cargo.toml` version.
- Updater signing and feed (REQ-PLT-50, REQ-NFR-160). The maintainer must supply these items. No agent creates a key or chooses a host.
  1. Generate a key pair: `npx tauri signer generate -w <path-outside-repo>`.
  2. Store the private key file content as the repository secret `TAURI_SIGNING_PRIVATE_KEY`. If the key has a password, also store `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
  3. Put the public key text in `tauri.conf.json` under `plugins.updater.pubkey`.
  4. Put the update feed URL (a `latest.json` on a host you control) in `plugins.updater.endpoints`.
  5. Add `src-tauri/tauri.release.conf.json` with `bundle.createUpdaterArtifacts: true`. Pass it only in the release build, so local builds stay unsigned.
  6. Add the `check-updater-json` job. It fails when `latest.json` has no signature for an installer.
  7. Add `tauri-plugin-updater` to `src-tauri`. Then update the banned-crate list in `scripts/ci/nfr.test.mjs` on purpose. It currently bans `tauri-plugin-updater` in every manifest.
- Until items 1 to 7 exist, a release has no updater signatures. REQ-PLT-50 and REQ-NFR-160 stay `Planned`.
- `licenses` job with `cargo about` (needs `about.toml`).
- Automatic publish of the draft release.

OS code signing (Apple notarization, Windows Authenticode) starts in M8. Until then the release notes explain the first-start warnings.

## Makefile

`make help` lists all targets.

| Target | Action |
|---|---|
| `install` | `npm ci` |
| `pdfium` | `scripts/pdfium/fetch.sh` |
| `tesseract` | `scripts/tesseract/vendor.sh` (bundle into `vendor/`) |
| `dev` | `pdfium`, then `npx tauri dev` |
| `build` | `pdfium`, `tesseract`, then `npx tauri build` |
| `test` | `pdfium`, `scripts/ci/test.sh`, `npm test` |
| `lint` | `scripts/ci/rust.sh` (rustfmt and clippy) |
| `ci` | `scripts/ci/web.sh`, `scripts/ci/rust.sh`, `scripts/ci/test.sh`. It does not run `lint.sh`, `audit.sh`, or `arch.sh`. |
| `arch` | `node scripts/arch/c4.mjs` (regenerate `docs/architecture/c4.md`). It checks crate edges, not frontend layers. |
| `fixtures-check` | `shasum -a 256 -c fixtures/SHA256SUMS` |
| `setup` | Install graphify hooks if `graphify` is on `PATH` |
| `graph` | `graphify update .` |

Planned targets: `check`, `ci-<job>`, `fixtures` (regenerate files), `golden-update`, `pdfium-update TAG=...`. `setup` does not run `npm ci` or fetch pdfium today.
