# Shared UI with SaiLoR

SaiLoR (`slr-helper`) and annowltate share the stack: Tauri 2, React 19, zustand 5, zod 4, Vite, Vitest. Both are GPL-3.0-only, so code can move in both directions.

## Decision

Start the shared code as a workspace package inside annowltate. Extract it to its own repository when SaiLoR adopts it.

Status: not started. This repository has no `packages/` folder, and `package.json` has no workspace entry.

| Option | Verdict | Reason |
|---|---|---|
| Workspace package `packages/owl-ui` in annowltate | **Chosen** | No publish step while the API changes. One commit changes package and app. |
| Separate repository and npm package now | Rejected for now | Publish and version overhead for every API change. Only one consumer at first. |
| Git submodule in both apps | Rejected | Detached heads, extra clone steps, no version semantics |
| Copy code into each app | Rejected | Fixes drift apart. SaiLoR already shows drift (Modal and SettingsDialog). |

Extraction trigger: SaiLoR starts to use the package. Steps:

1. `git subtree split --prefix=packages/owl-ui` (or `git filter-repo`) to keep history.
2. Push to a new repository with the same license.
3. Publish to npm as a scoped package. Pin exact versions in both apps.

## Package layout

| Export | Content |
|---|---|
| `owl-ui` | Framework-free and React parts. No `@tauri-apps/*` import. |
| `owl-ui/tauri` | Parts that call Tauri APIs |
| `owl-ui/theme.css` | Theme tokens |

Planned: a check that the root export never imports `@tauri-apps/*`. `dependency-cruiser` is not installed.

## Content

Line counts are from SaiLoR `main` on 2026-11-28 (`wc -l`). SaiLoR is not in this repository, so these counts were not re-checked here.

| Part | SaiLoR source | LOC today | Change |
|---|---|---|---|
| i18n core: `t()`, placeholder fill, language list | `src/i18n.ts` | 122 | Inject language list and locale loader |
| Modal with focus trap | `src/components/Modal.tsx` | 55 | none |
| Dropdown, ComboBox | `src/components/Dropdown.tsx`, `ComboBox.tsx` | 113, 299 | Labels as props, no `t()` inside |
| Splitter, Spinner, ErrorPanel | `src/components/` | 51, 14, 32 | none |
| Clipboard helper | `src/clipboard.ts` | 31 | none |
| Recent files store | `src/platform/recents.ts` | 87 | Storage key prefix as parameter |
| Settings storage | `src/state/settings.ts` | 158 | Key prefix and zod schema as parameters |
| Version compare and update check | `src/model/version.ts` | 197 | Repository name as parameter |
| UpdateNotice | inline in `src/App.tsx` | UNVERIFIED | Extract to a component first |
| Theme tokens (about 10 core CSS variables, light and dark) | `src/styles/index.css` | n/a | Extract tokens only, not app styles |
| IPC helpers: typed `invoke` with zod parse, error mapping | `src/platform/tauri.ts` | UNVERIFIED | Split generic parts from SaiLoR commands |
| Rust updater commands | `src-tauri/src/update.rs` | 169 | Stays a copy until a shared Rust crate is worth it |

The listed TypeScript files hold about 1,160 LOC. The SaiLoR inventory estimates about 2,000 LOC in total with the inline and IPC parts, and about 345 LOC that move without change.

Fix during extraction: SaiLoR `SettingsDialog.tsx` has its own focus trap instead of using `Modal`. The shared package has one dialog frame only.

## Not shared

| Part | Reason |
|---|---|
| SaiLoR `PlatformAdapter`, `SlrBridge` | App-specific |
| App styles beyond tokens | Each app keeps its own look |
| A UI component library | Neither app uses one. YAGNI. |
| An i18n library | SaiLoR works without one. The core is 122 LOC. |

## Rules

1. The package has no app state and no global stores.
2. Every user-visible string comes from a prop or the injected `t()`.
3. Every component has a `vitest` test before extraction.
4. Breaking changes bump the major version after extraction.
