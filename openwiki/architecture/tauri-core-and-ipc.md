---
type: component
title: Tauri Core, IPC and Authorization
description: How src-tauri wires adapters into the app, exposes IPC commands and the owl:// tile protocol, authorizes file paths, tracks window ownership of documents and guards unsaved changes.
tags: [tauri, ipc, authorization, windows, tiles, security, composition-root]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-00ff4b2512b6dbfa268cbfa4
    resource: repo://src-tauri/capabilities/default.json
  - id: openwiki-source-46c3825e60efa32ff5fae2cf
    resource: repo://src-tauri/src/edits.rs
  - id: openwiki-source-99b0214e9f2113a0f6a2cf92
    resource: repo://src-tauri/src/main.rs
  - id: openwiki-source-a2fde475b3fe2362b7361c83
    resource: repo://src-tauri/src/menu.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Tauri Core, IPC and Authorization

<!-- openwiki: broken internal link [/openwiki/architecture/domain-ports-and-errors.md] link "/openwiki/architecture/domain-ports-and-errors.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/architecture/pdf-engine.md] link "/openwiki/architecture/pdf-engine.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`src-tauri/src/main.rs` is the composition root. It builds the `PdfiumEngine`, the file watcher and the JSON settings store, and keeps them in one managed `App` state. The WebView only sees `#[tauri::command]` functions and the `owl://` protocol. See [Domain Ports and Errors](/openwiki/architecture/domain-ports-and-errors.md) for the port boundary and [PDF Engine](/openwiki/architecture/pdf-engine.md) for the engine.

## App state

`App` holds mutex-guarded maps keyed by `DocId`:

| Field | Purpose |
|---|---|
| `docs` | `DocEntry`: revision, name, path, password, file watch. |
| `locked`, `deferred` | Password-protected documents and tabs not loaded yet. |
| `edits` | Undo and redo snapshots (`edits.rs`). |
| `own_writes` | Fingerprint of bytes this app just wrote, so the watcher can ignore its own saves. |
| `owners` | Window label that owns each document. |
| `authorized` | Paths the user picked this session. |
| `settings` and `store` | Persistent settings and their JSON store. |

An `opening` mutex serializes opens, so one path is not opened twice. A path that is already open only emits `doc:focus`.

## Errors

Commands return `IpcError { code, detail }`. `code` is the stable `DomainError::code()` string. The frontend maps codes to messages. Some commands return plain code strings such as `link.scheme_blocked`.

## Path authorization

The WebView never sends a file path. Paths enter through native dialogs, command line arguments, OS open events and drag and drop, all inside Rust. `authorize` records the path. `require_authorized` rejects with `PathNotAuthorized` when a path is not in the session set, the recent files list, or a saved session, last session or saved group tab (REQ-NFR-120). `open_doc` and `write_file` both check it. Each save, save-as, extract, split and merge path is authorized after the user picks it in a dialog.

The Tauri capability `capabilities/default.json` applies to windows `main`, `doc-*` and `win-*`. It grants only core event, window and app defaults, title, close and fullscreen, the updater, and process restart. It has no fs, shell or opener permission. Links open through the `open_uri` command instead. That command accepts only web schemes and asks for confirmation unless the host is in the user's allowed domains. "Always" adds the host to the settings. The CSP in `tauri.conf.json` allows scripts from `self` only, and allows connections to `ipc:` and `owl:` only.

## Tile protocol

`owl://localhost/tile/{doc}/{rev}/{page}/{scale}/{x}/{y}` renders one tile. A trailing `/plain` segment renders without annotations. The handler checks:

- Path shape and numbers. A bad shape returns 404 and bad numbers return 400.
- Scale in 0.05 to 16.
- The revision equals the current `rev` of the document. A stale revision returns 410 Gone, so the frontend drops old tiles after a reload.

The body is width and height as little-endian `u32`, then RGBA bytes. `PageOutOfRange` maps to 404 and other engine errors map to 500.

## Windows, tabs and ownership

Window labels decide behavior:

- `main`: the first window.
- `win-*`: secondary windows with a tab bar (`window_new`).
- `doc-<id>`: a detached window that shows one document (`tab_detach`).

`owners` records which window holds each document. A document opens in the last focused tab window (`last_active`), and a detached window never takes new tabs. `tab_move`, `tab_adopt` and `move_to_main` change the owner and tell the windows. Close handling in `on_window_event` prevents closing when the window has unsaved documents and emits `app:close_requested` to that window. A detached window checks its own document. A secondary window checks its own documents. The main window checks all documents.

## Reopen and reload

<!-- openwiki: broken internal link [/openwiki/workflows/editing-and-saving.md] link "/openwiki/workflows/editing-and-saving.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
`reopen` increments `rev`, reopens the engine with new bytes and the stored password, and emits `doc:reloaded` or `doc:reload_failed`. Edits, disk reloads and undo use it. See [Editing, Undo and Saving](/openwiki/workflows/editing-and-saving.md).

## Undo store

`Edits` keeps byte snapshots: at most `UNDO_MAX` (10) undo entries, a redo stack that clears on a new edit, and `saved_at`, the undo depth at the last save. `dirty()` is true when the current depth differs from `saved_at`. Undoing back to the saved depth makes the document clean again. When old entries drop off, `saved_at` shifts or becomes unknown.

## Menu

`menu.rs` builds native menus from a static table. Entries are command ids from `src/model/commands.ts` with label keys from the `en` and `de` locale files, which are embedded at build time. A selected item emits `menu:command` to the frontend, which runs the command. The `menu_set` command updates labels when the language changes.

## Documentation drift

<!-- openwiki: broken internal link [/openwiki/architecture/overview.md] link "/openwiki/architecture/overview.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
The IPC table in `docs/plan/architecture.md` omits `window_new` and `tab_move`. See [Overview](/openwiki/architecture/overview.md).
