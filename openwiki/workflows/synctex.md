---
type: workflow
title: SyncTeX Forward and Inverse Search
description: How a LaTeX editor jumps to a PDF position (forward search) and how a click in the PDF opens the editor at the source line (inverse search), including the parser, argument handling and access checks.
tags: [workflow, synctex, latex, forward-search, inverse-search, editor]
verified:
  - by: openwiki/0.7.3
    at: 2026-12-18T15:53:34.552Z
sources:
  - id: openwiki-source-3dbdec354950c058a9b7c849
    resource: repo://crates/synctex/src/lib.rs
  - id: openwiki-source-668a05f8501ade278052354f
    resource: repo://crates/watch/src/lib.rs
  - id: openwiki-source-99b0214e9f2113a0f6a2cf92
    resource: repo://src-tauri/src/main.rs
  - id: openwiki-source-c3b3fe5504381eee3396abfc
    resource: repo://src-tauri/src/synctex.rs
generated: { by: "claude-code", at: "2026-12-18T15:53:34.552Z" }
---

# SyncTeX Forward and Inverse Search

<!-- openwiki: broken internal link [/openwiki/architecture/tauri-core-and-ipc.md] link "/openwiki/architecture/tauri-core-and-ipc.md" is root-absolute, which no real consumer resolves against the repository root (not a coding agent reading the page, not GitHub's Markdown renderer, not a local viewer); use a path relative to this file instead. Fix the href or restore the target, then delete this comment. -->
The crate `annowltate-synctex` implements the `SourceMap` port. `src-tauri/src/synctex.rs` wires it to the app. See [Tauri Core, IPC and Authorization](/openwiki/architecture/tauri-core-and-ipc.md) for the shell.

## Parser

`SyncTexParser` in `crates/synctex/src/lib.rs` parses `.synctex.gz` or plain `.synctex` bytes. It does no file access. Paths are normalized lexically (`.` and `..`) and resolved against the PDF folder. Scaled points are converted to PDF points with the SyncTeX ratio. A test checks that plain and gzip input give the same answer.

`synctex_file` in `annowltate-watch` picks the companion file next to the PDF. If both `.synctex.gz` and `.synctex` exist, the newer file wins.

## Forward search

Command line: `annowltate --synctex-forward <tex>:<line>[:<column>] <pdf>`. The column is parsed and dropped, since SyncTeX has no columns.

1. `forward_request` parses `argv`. At startup the request is stored in `App.synctex_forward`. `app_ready` takes it and runs it once the frontend is ready, and it takes precedence over session restore. A second instance passes the request through the single-instance callback.
2. `forward` opens the PDF if needed (`ensure_open`) and reads the companion file.
3. The TeX path is made absolute. `require_source_access` allows it when the source is under the PDF folder, and otherwise requires an authorization.
4. The parser maps file and line to a page and rectangle. If none exists, the error is `synctex.no_position`.
5. The core emits `synctex:target` with `doc`, `page` and `rect`. Failures go to the WebView as `synctex:error`.

## Inverse search

The user clicks with Ctrl (Cmd on macOS). `isInverseClick` in `src/model/synctex.ts` decides this. The click calls `synctex_inverse` with page and point.

1. `inverse` reads the companion file for the document's path and asks the parser for a source location.
2. The source file must exist (`synctex.source_missing`) and pass `require_source_access`.
3. The editor command comes from settings (`synctex_editor`). It is an argument list, and the first item is the program. The core starts it without a shell and does not wait on the UI thread.
4. `fill` replaces `%f`, `%l` and `%c` in one pass. A file name that contains `%l` stays as it is.
5. An empty list gives `synctex.editor_unset`. A spawn failure gives `synctex.editor_failed`.

Presets for VS Code, TeXstudio, Zed, Vim and Emacs live in `editorPresets` in the frontend. `parseEditor` turns one-argument-per-line text into the list. `synctex_editor_set` rejects an empty program.

## Security

- The companion file is read only for an authorized PDF (REQ-NFR-120). It is derived from the PDF path, not from user input.
- Source paths outside the PDF folder need an explicit grant.
- Editor arguments are never joined into a shell string.

Tests in `main.rs` and `synctex.rs` cover the grant rules and argument filling.
