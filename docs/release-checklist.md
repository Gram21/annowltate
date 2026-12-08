# Release checklist

Use this checklist before each release.
The release workflow is `.github/workflows/release.yml`. It runs when you push a `v*` tag.

## Before you tag

1. Set the version in `package.json`. Use the same version in the tag.
2. Set the GitHub secret `TAURI_SIGNING_PRIVATE_KEY`. Use the repository settings under Actions secrets.
3. Set the GitHub secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Check that `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` is not the placeholder.
5. Check that `scripts/conformance/verapdf.env` pins a stable veraPDF release. Do not pin a development build.
6. Run `make ci`. Expect no errors.
7. Run `make arch`. Expect no errors and no changed files under `docs/architecture/`.

Warning: Do not commit the signing key or its password.

## Build the draft release

1. Push a tag `v<version>` that matches `package.json`. The `release` job fails on a mismatch.
2. Wait for the `Release` workflow to finish.
   If CI for the tagged commit passed, the workflow skips the CI run.
   If CI for the tagged commit is running, the workflow waits for it.
   If no CI run appears, the workflow runs CI.
   The `release` environment prompt appears only after CI passes.
3. Check the `check-updater-json` job. It must pass.
4. Open the draft release. Replace the default release notes.
5. Check that the release has `latest.json`, installers for each OS, `SHA256SUMS.txt`, and the SBOM files.

## Publish

1. Publish the draft release.
2. Check that `https://github.com/Gram21/annowltate/releases/latest/download/latest.json` serves the new version.

Warning: A draft release does not serve `releases/latest/download/latest.json`. The update check fails until you publish.

## Manual checks

1. Run the Acrobat checklist in [testing.md](plan/testing.md#acrobat-checklist) on the release build.
2. Record the result in the table below.

| Version | Date | Acrobat version | Result |
|---|---|---|---|
