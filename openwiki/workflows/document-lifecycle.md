---
type: workflow
title: Document Lifecycle
description: How a document is opened, unlocked, reloaded after disk changes with conflict handling, restored from a session, moved between windows and closed.
tags: [workflow, open, reload, live-reload, session, tabs, close, password]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-99b0214e9f2113a0f6a2cf92
    resource: repo://src-tauri/src/main.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# Document Lifecycle

<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
<!-- openwiki: broken internal link [/openwiki/architecture/watch-and-persistence.md] link "/openwiki/architecture/watch-and-persistence.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
The Rust core owns the lifecycle. The WebView holds only a `DocId`. Code is in `src-tauri/src/main.rs`. See [Tauri Core, IPC and Authorization](/openwiki/architecture/tauri-core-and-ipc.md) for state and [File Access, Settings and Watching](/openwiki/architecture/watch-and-persistence.md) for the watcher.

## Open

1. A path arrives from a dialog, a command line argument, an OS open event, drag and drop, a recent entry or a restored session. `open_path_in` marks it authorized and takes the `opening` lock.
2. If a document with this path is open, the core emits `doc:focus` and returns the existing id.
3. Otherwise `open_new` allocates a `DocId`, sets the owner window and calls `open_doc`.
4. `open_doc` reads all bytes, opens them in the engine at revision 0, records the file in recent files, and starts a `FileWatch` with the settle time from settings. It stores a `DocEntry` and emits `doc:opened` to the owner window.

A failed open does not return an error to the caller. `report_open` emits `doc:open_failed` with the file name and error code.

Before the app is ready, startup paths wait in `startup`. `app_ready` marks the app ready and opens them. If a SyncTeX forward request waits, it runs instead of a session restore.

## Password-protected files

If the engine returns `PasswordRequired`, `report_open` stores the path in `locked` and emits `doc:password_required`. The `doc_unlock` command removes the entry and retries with the password. A wrong password puts the entry back and returns the error. The password is kept in the `DocEntry` so later reloads can reopen the file.

## Live reload and conflicts

The watcher callback runs when file content changes and the new file looks like a complete PDF:

- If the hash equals the fingerprint of the app's own last write (`own_writes`), it does nothing.
- If the document has unsaved edits, it emits `doc:conflict` and does not change anything. The user then decides, for example with `doc_reload_disk`.
- Otherwise it drops the undo history and calls `reload`.

`reload` calls `reopen`, which increments the revision, reopens the engine with the new bytes and emits `doc:reloaded`. On failure it emits `doc:reload_failed` with the code. The new revision makes the tile protocol reject old tile requests with 410 Gone.

`doc_live_set` pauses or resumes live reload per document. `doc_reload_disk` forces a reload from disk. It requires a complete PDF, marks the bytes as seen and clears the undo history.

## Sessions and deferred tabs

The frontend sends the tab list with `session_save`. Settings keep the current session, the last non-empty session (`remember_session`) and named saved groups. The session start mode is `Restore`, `Ask` or `Empty`.

- `Restore` runs `restore_session` in `app_ready`.
- `Ask` offers a restore through `session_ask_pending` only if a last session exists and no file is open.

`restore_session` removes duplicate tabs. It opens the active tab immediately. Other tabs get a new `DocId` and stay in `deferred`, so a session with many tabs does not open all files. Each restored tab has a status: `Open`, `Pending` (file exists, loads on demand) or `Missing`. `tab_load` opens a deferred tab when the user selects it. `tab_relocate` lets the user pick a new file for a missing tab. A deferred tab that needs a password moves to the locked flow.

## Windows

<!-- openwiki: broken internal link [/openwiki/architecture/frontend.md] link "/openwiki/architecture/frontend.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
Tabs belong to a window. `window_new` creates a `win-*` window. `tab_detach` moves a document into its own `doc-<id>` window. `tab_move` and `tab_adopt` move a document back or between windows. The core changes the owner, and events go to the owner window. Frontend handling is in [Frontend](/openwiki/architecture/frontend.md).

## Close

`doc_close` checks for unsaved edits. If dirty, it shows a native dialog with save, discard and cancel. Cancel returns `false` and keeps the tab. Save runs `save_doc` first. `discard_doc` removes edits, own-write data, the entry and the owner, closes the engine document, and pushes the path to the `closed` list that `tab_reopen` uses. Dropping the `DocEntry` drops its `FileWatch`, which stops polling.

Closing a window with dirty documents is blocked, and the window gets `app:close_requested`. See the core page for the per-window rule.
