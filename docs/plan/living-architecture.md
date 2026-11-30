# Living Architecture

The Mermaid flowchart diagrams come from code plus one small hand-written model. CI fails if the committed diagrams are stale (REQ-NFR-180) or if code breaks an allowed edge (REQ-NFR-170).

## Inputs

| Input | Owner | Content |
|---|---|---|
| `architecture/model.yaml` | Hand-written | System, people, external systems, containers, component mapping, allowed edges, extra relations |
| `cargo metadata --format-version 1 --no-deps` | Derived | Workspace crates and their path dependencies |
| `npx depcruise src --output-type json` | Derived | Frontend modules and imports, folded to the 4 layers |

The model holds only facts that code cannot show: people, external systems, and runtime relations such as IPC.

```yaml
system: { id: annowltate, name: annowltate, description: PDF reader and editor }
people:
  - { id: user, name: User, description: Reads, annotates, and edits PDFs }
external:
  - { id: fs, name: File system, description: Source PDFs, settings }
  - { id: latex, name: LaTeX toolchain, description: Rewrites source PDFs }
  - { id: github, name: GitHub Releases, description: Update manifest and installers }
  - { id: browser, name: Web browser, description: Opens web links }
  - { id: editor, name: Text editor, description: Inverse search target and forward search caller }
  - { id: printer, name: OS print system, description: Native print dialog and printers }
containers:
  - { id: webview, name: WebView UI, tech: React 19, TypeScript }
  - { id: core, name: Rust core, tech: Tauri 2, pdfium, lopdf }
components:
  webview:
    - { id: ui, source: src/ui }
    - { id: state, source: src/state }
    - { id: platform, source: src/platform }
    - { id: model, source: src/model }
  core:
    - { id: app, source: crate:annowltate }
    - { id: domain, source: crate:annowltate-domain }
    - { id: pdf, source: crate:annowltate-pdf }
    - { id: watch, source: crate:annowltate-watch }
    - { id: ocr, source: crate:annowltate-ocr }
    - { id: synctex, source: crate:annowltate-synctex }
allowed:
  - [ui, state]
  - [ui, model]
  - [state, platform]
  - [state, model]
  - [platform, model]
  - [app, "*"]
  - [pdf, domain]
  - [watch, domain]
  - [ocr, domain]
  - [synctex, domain]
relations:
  - [user, webview, Uses]
  - [platform, app, "IPC and owl:// protocol"]
  - [watch, fs, "Reads, writes, watches"]
  - [latex, fs, Writes PDFs]
  - [app, github, Checks for updates, HTTPS]
  - [app, browser, Opens web links]
  - [app, editor, Starts for inverse search]
  - [editor, app, Forward search via CLI]
```

## Generator

`scripts/arch/c4.mjs`, plain Node.js plus the `yaml` npm package (license ISC, UNVERIFIED).

| Mode | Behavior |
|---|---|
| `node scripts/arch/c4.mjs` | Write `docs/architecture/c4.md` |
| `node scripts/arch/c4.mjs --check` | Run all checks. Exit 1 on any failure. Write nothing. |

Steps:

1. Read `model.yaml`, cargo metadata, and a text scan of `src/` imports.
2. Map each crate and each `src/` module to one component by `source`.
3. Derive component edges from crate dependencies and from imports.
4. Run the checks below.
5. Render 2 Mermaid `flowchart LR` diagrams: the system context, and the containers with their components.
6. Sort all elements and edges by id. Output is byte-stable for the same input.
7. Replace only the text between `<!-- c4:begin -->` and `<!-- c4:end -->` markers.

Checks:

| Check | Fails when |
|---|---|
| Coverage | A workspace member or a top-level `src/` folder has no component |
| No ghost | A component `source` matches no crate or folder |
| Allowed edges | A derived edge is not in `allowed` |
| Domain purity | `annowltate-domain` has a dependency other than `serde` or `thiserror` |
| Tauri imports | A non-test file outside `src/platform` imports `@tauri-apps/*` |

A cycle check is planned. It needs `dependency-cruiser`, which is not installed.

Tests in `scripts/arch/c4.test.mjs` (run by `vitest`) seed one violation per check and one stale diagram.

## CI

The `arch` job runs `scripts/ci/arch.sh`:

1. `npm ci`
2. `node scripts/arch/c4.mjs`, which runs all checks and writes the diagrams
3. `git diff --exit-code -- docs/architecture`

Step 3 fails if a developer changed dependencies but did not run `make arch`.

## Rendering fallback

The generator emits `flowchart` diagrams with `subgraph` boundaries. It does not emit Mermaid `C4Context`, `C4Container`, or `C4Component`, because Mermaid marks C4 support as experimental.

## Rejected

| Option | Reason |
|---|---|
| Structurizr DSL and CLI | Structurizr CLI is archived. Extra Java tool. |
| Hand-drawn diagrams | Drift from code |
| `cargo-modules` graph | Module level is too fine for these diagrams. Crate level covers the core. |
| PlantUML C4 | Needs a server or Java to render. Mermaid renders in GitHub. |
