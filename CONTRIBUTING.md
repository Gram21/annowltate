# Contributing

This file explains how to report issues and send changes to annowltate.
For build and test commands, read [DEVELOPMENT.md](DEVELOPMENT.md).

## Report an issue

1. Open the [issue tracker](https://github.com/Gram21/annowltate/issues).
2. Search for an existing issue about the same problem.
3. If no issue exists, open a new issue.
4. Describe the steps that cause the problem. Include the app version and the operating system.

Warning: Do not attach private PDF files to an issue. Make a small sample file that shows the problem.

Warning: Do not report a security problem in a public issue. Follow [SECURITY.md](SECURITY.md).

## Branch model

1. Create your branch from `dev`.
2. Use a prefix that matches the commit type, for example `fix/` or `docs/`.
3. Open a pull request into `main`.

Caution: CI runs on pull requests and on pushes to `main` and `release/**` only. A push to `dev` does not start CI.

## Commits

- Use Conventional Commits. Use a prefix such as `feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `chore:`, or `ci:`.
- Keep each commit to one change.
- Do not add attribution or co-author trailers to commits or pull request text.
- Do not commit `WRITING_STYLE.md` or `REVIEW_GUIDE.md`. Keep them local.

## Before you push

1. Run `make ci`. It runs the web, Rust lint, and Rust test checks.
2. Run `make arch` after you change a dependency or an import.
3. Run `make notices` after you change `Cargo.lock` or `package-lock.json`.

## Requirements and tests

- Cite the requirement ID at the start of each test name that checks a requirement, for example `REQ-CFG-210`.
- Run `make trace` to list requirements that lack a test or source citation.
- Read [docs/requirements/index.md](docs/requirements/index.md) before you add or change a requirement.

## Interface text

- Keep `src/locales/en.json` and `src/locales/de.json` consistent. Every key must exist in both files.
- Run `npm test` after you change a locale file.
- Read [docs/translations.md](docs/translations.md) before you add a language.

## Architecture

- Follow the crate and frontend layer rules in [docs/plan/architecture.md](docs/plan/architecture.md).
- Read the summary in [DEVELOPMENT.md](DEVELOPMENT.md#architecture-rules). Do not copy the rules into other files.

## License

The project is licensed under GPL-3.0-only. See [LICENSE](LICENSE). Submitted changes are published under the same license.
