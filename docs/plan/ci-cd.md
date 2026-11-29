# CI/CD

GitHub Actions, modeled on SaiLoR `.github/workflows/ci.yml` and `release.yml`. No Zenodo job.

## Principles (from SaiLoR)

| Rule | Detail |
|---|---|
| Workflows only provision tools and call scripts | Each job runs `scripts/ci/<job>.sh`. Each script has a `make ci-<job>` target. Developers run the same checks locally. |
| Pin every action by commit SHA | Comment with the tag, for example `# v7` |
| Least privilege | Top-level `permissions: contents: read`. Jobs add only what they need. |
| Cancel stale runs | `concurrency: { group: ${{ github.workflow }}-${{ github.ref }}, cancel-in-progress: true }` |
| Triggers | `push` to `main` and `release/**`, every `pull_request`, `workflow_dispatch`. `paths-ignore` for docs-only changes outside `docs/plan` and `docs/requirements`. |
| Header comment lists every job | Keep it in sync. SaiLoR's header misses 2 jobs ([ASSUMPTIONS.md](../../ASSUMPTIONS.md)). |

## `ci.yml` jobs

| Job | Runner | Script | Checks | Requirements |
|---|---|---|---|---|
| `build` | `ubuntu-latest` | `scripts/ci/build.sh` | `npm ci`, `tsc --noEmit`, ESLint, `vitest run`, dependency-cruiser, locale parity, `vite build` | CFG-80, NFR-170 |
| `rust` | `ubuntu-latest` | `scripts/ci/rust.sh` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, golden tests | most `Unit`, `Integration`, `Golden` |
| `integration` | 5-target matrix | `scripts/ci/integration.sh` | `cargo test --workspace --test '*'` with the platform pdfium binary. Live reload tests. | LIV, PLT-100 |
| `lint` | `ubuntu-latest` | `scripts/ci/lint.sh` | `actionlint`, `shellcheck`. No `hadolint` (no Dockerfiles). | |
| `deny` | `ubuntu-latest` | `scripts/ci/deny.sh` | `cargo deny check licenses bans advisories sources` | NFR-200 |
| `npm-audit` | `ubuntu-latest` | `scripts/ci/npm-audit.sh` | `npm audit --omit=dev --audit-level=high`, npm license check against the same allow list | NFR-200 |
| `trace` | `ubuntu-latest` | `scripts/ci/trace.sh` | Convert requirements, run OpenFastTrace 4.11.0 (JAR pinned by SHA-256), upload report | NFR-190 |
| `arch` | `ubuntu-latest` | `scripts/ci/arch.sh` | `node scripts/arch/c4.mjs --check`, then `git diff --exit-code docs/architecture/` | NFR-170, NFR-180 |
| `fixtures` | `ubuntu-latest` | Planned, no script. Use `make fixtures-check` | Compare fixtures with `fixtures/SHA256SUMS` | |
| `outputs` | `ubuntu-latest` | `scripts/ci/outputs.sh` | Planned, not in `ci.yml`: `qpdf --check`, veraPDF (`verapdf/cli` image pinned by digest), redaction byte search on test outputs | NFR-90, PDA, PGE-250--290 |
| `conformance` | `ubuntu-latest` | `scripts/ci/conformance.sh` | Round-trip matrix of [testing.md](testing.md#annotation-conformance): `mutool`, `pdftoppm`, pdf.js, `qpdf --json` on test outputs and foreign fixtures. Tools come from apt and npm in the job only. | ANN-200--270, FRM-50, FRM-190, NFR-240 |
| `tauri-build` | 5-target matrix | `scripts/ci/bundle.sh` | Debug bundle per target. Report installer size. | NFR-60 |
| `e2e` | `ubuntu-24.04`, `windows-latest` | `scripts/ci/e2e.sh` | WebdriverIO plus `tauri-driver` | `E2E` |
| `e2e-macos` | `macos-15` | `scripts/ci/probe.sh` | Probe smoke build | PLT-10 |
| `fuzz` | `ubuntu-latest`, weekly `schedule` only | `scripts/ci/fuzz.sh` | 5 minutes `cargo fuzz` | NFR-80 |

5-target matrix:

| Target | Runner |
|---|---|
| `aarch64-apple-darwin` | `macos-15` |
| `x86_64-apple-darwin` | `macos-15` (cross build) |
| `x86_64-pc-windows-msvc` | `windows-latest` |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` |
| `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` |

Linux builds use Ubuntu 22.04 for the glibc 2.35 floor (REQ-PLT-30).

## pdfium supply

1. `pdfium.lock` lists release tag, asset name, and SHA-256 per target.
2. `scripts/pdfium/fetch.sh <target>` downloads the asset into `src-tauri/resources/pdfium/`.
3. The script checks the SHA-256 from `pdfium.lock`. On mismatch it stops with exit code 1.
4. The script runs `gh attestation verify --repo bblanchon/pdfium-binaries` if `gh` is present. CI always has `gh`.
5. `make pdfium-update TAG=chromium/NNNN` rewrites `pdfium.lock` after a manual review.

The same pattern applies to tessdata files (`tessdata.lock`).

## License gate

`deny.toml` allow list. Each license is compatible with GPL-3.0-only.

| SPDX | Note |
|---|---|
| `MIT`, `MIT-0`, `ISC`, `BSD-2-Clause`, `BSD-3-Clause`, `0BSD`, `Zlib`, `BSL-1.0` | Permissive |
| `Apache-2.0`, `Apache-2.0 WITH LLVM-exception` | Compatible with GPLv3, not with GPLv2 |
| `CC0-1.0`, `Unicode-3.0` | |
| `MPL-2.0` | Compatible unless marked "Incompatible With Secondary Licenses" |
| `LGPL-2.1-or-later`, `LGPL-3.0-or-later`, `GPL-3.0-only`, `GPL-3.0-or-later` | |

Not allowed: `GPL-2.0-only`, `AGPL-*`, `SSPL-*`, `CC-BY-SA-*`, `BUSL-*`, any `NOASSERTION`.
CI-only tools (MuPDF `mutool` AGPL-3.0, poppler GPL, veraPDF, qpdf, pdf.js) run as separate processes in CI jobs. They are not dependencies, not linked, and not shipped, so the gate does not apply to them.
The vendored C SyncTeX parser, if the M2 spike picks it, goes into `about.toml` by hand.
Native parts outside Cargo (PDFium and its third-party code, Tesseract, Leptonica, tessdata, ICC profile, fonts) are listed by hand in `about.toml` and checked in review.
`bans`: `tauri` and `tauri-*` only as dependencies of `src-tauri`. `pdfium-render` only in `annowltate-pdf`. `objc2-pdf-kit` and direct `gtk` and `windows` print features only in `annowltate-print`. `wrappers` enforce both.

## `release.yml`

Trigger: tag `v*`. Steps follow SaiLoR without the `zenodo` job.

| Job | Work |
|---|---|
| `release` | Check: tag equals `package.json` and `Cargo.toml` version. Updater `pubkey` does not start with `REPLACE_`. `TAURI_SIGNING_PRIVATE_KEY` is set. Create a draft release. |
| `build` | 5-target matrix. `scripts/pdfium/fetch.sh`, then `tauri-action` with `tauri.release.conf.json`. Upload bundles and updater signatures. |
| `check-updater-json` | `latest.json` lists all 5 platforms with signatures (REQ-PLT-40) |
| `sbom` | `cargo cyclonedx` 0.5.10 and `npm sbom --sbom-format cyclonedx` (format flag UNVERIFIED) |
| `licenses` | `cargo about generate` 0.9.3 to `THIRD_PARTY_LICENSES.html`, bundled and attached |
| `checksums` | `SHA256SUMS` over all assets. `actions/attest-build-provenance` for each asset (REQ-NFR-160). Publish the draft. |

OS code signing (Apple notarization, Windows Authenticode) starts in M8. Until then the release notes explain the first-start warnings.

## Makefile

`make help` lists all targets, as in SaiLoR.

| Target | Action |
|---|---|
| `setup` | `npm ci`, fetch pdfium and tessdata, install graphify hooks |
| `dev` | `tauri dev` |
| `check` | `ci-build`, `ci-rust`, `ci-lint`, `ci-deny`, `ci-arch`, `ci-trace` |
| `ci-<job>` | Run one CI job script |
| `fixtures-check` | Verify fixture hashes against `fixtures/SHA256SUMS`. A `fixtures` target that regenerates files is planned. |
| `golden-update` | Rewrite golden reference images |
| `arch` | Regenerate `docs/architecture/c4.md` |
| `graph` | `graphify update .` |
| `pdfium-update TAG=...` | Update `pdfium.lock` |
