---
type: subsystem
title: Frontend Layers and State
description: How the React/TypeScript WebView is split into model, platform, state and ui layers, how the zustand store reacts to core events, and how pages are drawn from tiles.
tags: [frontend, react, zustand, ipc, tiles, i18n]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-05571a4c83e3b70b57dcd4fb
    resource: repo://scripts/arch/c4.mjs
  - id: openwiki-source-4f3d41d8eeceeefd71e1f36a
    resource: repo://src/model/tiles.ts
  - id: openwiki-source-36416d2a2cd8251f048f0431
    resource: repo://src/model/zoom.ts
  - id: openwiki-source-daad87f455ffa7cd91d87551
    resource: repo://src/platform/ipc.ts
  - id: openwiki-source-89409d7a9c0280067e058c1a
    resource: repo://src/state/store.ts
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Frontend Layers and State

<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
The frontend lives in `src/`. It is a React app (`src/main.tsx`, `src/ui/App.tsx`) with a zustand store. It never reads files. It asks the Rust core through [IPC](/openwiki/architecture/tauri-core-and-ipc.md) and draws what comes back.

## Layers

| Layer | Folder | Role |
|---|---|---|
| model | `src/model/` | Pure types and functions with their own tests: tab and group reducers, zoom math, tile grid, command registry, i18n lookup, undo history, text selection, search, keyboard moves. |
| platform | `src/platform/` | The only code that imports `@tauri-apps/*`. `ipc.ts` holds one typed wrapper per command and per event. |
| state | `src/state/store.ts` | One zustand store per window plus action helpers. |
| ui | `src/ui/` | Components. They import `state` and `model`, not `platform`. |

<!-- openwiki: broken internal link [/openwiki/architecture/overview.md] link "/openwiki/architecture/overview.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`scripts/arch/c4.mjs` enforces the rules. It scans imports, reports any `@tauri-apps` import outside `src/platform`, rejects edges that `architecture/model.yaml` does not allow, and checks that `annowltate-domain` depends only on `serde` and `thiserror`. `make arch` runs it. See [Architecture Overview](/openwiki/architecture/overview.md).

## IPC wrapper

`src/platform/ipc.ts` wraps `invoke` calls with snake_case command names. The frontend passes a numeric document id, never a path. Replies that carry structure (outline, links, search hits, annotations, session restore, OCR status, sync targets) are parsed with zod schemas. Event helpers such as `onDoc`, `onDirty`, `onConflict`, `onReloadFailed`, `onPasswordRequired` and `onSynctexTarget` validate their payloads before they call the handler.

`fetchTile` requests `owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}` (with `/plain` to omit annotations). On Windows it uses `http://owl.localhost`. The body is two little-endian `u32` values (width, height) followed by raw RGBA bytes. `fetchTile` turns it into `ImageData`.

## Rendering pages

- `src/model/tiles.ts` splits a page into a grid of 512-pixel tiles (`TILE_SIZE`).
- `src/model/zoom.ts` computes the tile scale as zoom times device pixel ratio, rounded to two decimals and capped at `MAX_TILE_SCALE` (16).
- `Page` in `src/ui/Page.tsx` renders one canvas per tile, then text and annotation interaction layers on top. The `rev` prop is part of every tile URL, so a reload gives new URLs and old tiles are not reused.
- A page rendered with a fixed zoom (previews) skips the interaction layers.

## State and core events

`useStore` holds tabs and groups, per-document info, dirty/conflict/stale flags, view state (zoom, mode, current page), tool state, text selection, redaction marks, OCR progress and settings. Tab and group transitions are pure reducers in `src/model/tabs.ts` (`addTab`, `closeTab`, `reopenTab`). Pinned tabs sort first and closed tabs are kept for reopen.

`subscribeDocs()` connects the store to the core. It subscribes to `doc:opened`, `doc:reloaded`, `doc:dirty`, `doc:conflict`, `doc:focus`, `tab:incoming`, `app:close_requested`, `doc:reload_failed`, `synctex:target`, `synctex:error`, `doc:password_required`, `doc:open_failed`, `ocr:progress` and `ocr:component_progress`. It then branches on the window label:

- A label `doc-<id>` is a detached window. It adopts that one document with `tabAdopt`.
- A label starting with `win-` is a secondary window. It starts empty and does not restore a session.
- Any other label is the main window. It calls `appReady` to receive the session to restore, and may show an "ask" prompt when the start mode is `ask`. It then subscribes to session saving.

On `doc:opened` the store reads the saved page and zoom with `docView` and restores them. It also checks whether the document is signed.

The undo and redo flags do not come from the core. The core reports only `doc:dirty`.

## Commands, menu and i18n

`src/model/commands.ts` is the registry of command ids with a label key, icon and default shortcuts. The native menu is rebuilt from it. `subscribeMenu` pushes locale, shortcut labels and disabled command ids to the core with `menu_set`, and the core sends `menu:command` back to the focused window. `src/model/i18n.ts` looks up keys in the `en` and `de` catalogs (`src/locales/*.json`). A test keeps the catalogs aligned.

## Tests

Model files have a `*.test.ts` next to them. Store behavior is covered by `src/state/store.*.test.ts`, UI by `src/ui/*.test.tsx` and `a11y.test.tsx`, with IPC mocked at the platform layer.
