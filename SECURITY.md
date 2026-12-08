# Security policy

## Supported versions

Only the latest release receives security fixes.

## Report a vulnerability

Warning: Do not open a public issue for a security problem.

1. Open the repository on GitHub.
2. Select **Security**, then **Report a vulnerability**.
3. Describe the problem, the affected version, and the steps to reproduce it.
4. Attach a sample PDF file only if it is needed to reproduce the problem.

If private reporting is not available, open an issue that asks for a private contact. Do not include details in that issue.

## What happens next

The maintainer reads each report and replies as soon as possible.
The maintainer fixes confirmed problems in the next release and credits the reporter on request.

## Scope

The application opens PDF files and optional LaTeX sources from the local disk.
Reports about these areas are in scope:

- Parsing of malformed or hostile PDF files.
- Handling of passwords, signatures, and redaction.
- The update check and the signed update package.
- The release workflow and its signing key.

Reports about missing features are out of scope.

## Dependency checks

CI runs `npm audit` and `cargo audit` on every run.
A weekly workflow opens a pull request with dependency updates.
See [docs/plan/ci-cd.md](docs/plan/ci-cd.md) for details.
