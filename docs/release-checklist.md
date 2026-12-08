# Release checklist

Use this checklist before each release.
The release workflow is `.github/workflows/release.yml`. It runs when you push a `v*` tag.

## Before you tag

1. Set the version in `package.json`. Use the same version in the tag.
2. Set the secret `TAURI_SIGNING_PRIVATE_KEY`. Use the repository secrets or the `release` environment secrets.
3. If the signing key has a password, set the secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Run `node scripts/ci/check-updater.mjs config src-tauri/tauri.conf.json`. Expect exit code 0.
   - The command exits 1 while `plugins.updater.pubkey` holds `REPLACE_WITH_PUBLIC_KEY`.
5. Check that `scripts/conformance/verapdf.env` pins a stable veraPDF release.
6. Run `make ci`. Expect no errors.
7. Run `make arch`. Then run `git status`. Expect no changed files under `docs/architecture/`.

Warning: Do not commit the signing key or its password.

## Build the draft release

1. Push a tag `v<version>` that matches `package.json`. The `release` job fails on a mismatch.
2. Wait for the `Release` workflow to finish. The `check` job reads the CI result for the tagged commit:
   - If CI for the commit passed, the `ci` job is skipped.
   - If CI for the commit is running, `check` waits for it, up to 45 minutes.
   - If no CI run appears within 2 minutes, the `ci` job runs CI.
   - If CI for the commit failed, the release does not start.
3. Approve the `build` jobs if the `release` environment requires approval.
4. Check the `check-updater-json` job. It must pass.
5. Open the draft release. Replace the default release notes.
6. Check that the draft has these assets:
   - `latest.json`
   - One installer for each OS: `.dmg`, `-setup.exe`, `.AppImage`, `.deb`, and `.rpm`
   - `tesseract-<platform>.tar.gz` for each of the five platforms
   - `SHA256SUMS.txt`
   - `sbom-npm.cdx.json` and `sbom-rust.cdx.json`

Caution: A manual run of `Release` on a branch creates the tag `v<version>` at that commit. Push a `v*` tag instead.

## Publish

1. Publish the draft release.
2. Check that `https://github.com/Gram21/annowltate/releases/latest/download/latest.json` serves the new version.

Warning: A draft release does not serve `releases/latest/download/latest.json`. The update check fails until you publish.

## Manual checks

1. Run the Acrobat checklist in [testing.md](plan/testing.md#acrobat-checklist) on the release build.
2. Record the result in the table below.

| Version | Date | Acrobat version | Result |
|---|---|---|---|
