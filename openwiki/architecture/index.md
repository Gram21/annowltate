# Files

- [Domain Ports and Errors](domain-ports-and-errors.md) - The annowltate-domain crate holds shared types, stable error codes, the port traits that adapters implement, and the OCR component install logic written against those ports.
- [Frontend Layers and State](frontend.md) - How the React/TypeScript WebView is split into model, platform, state and ui layers, how the zustand store reacts to core events, and how pages are drawn from tiles.
- [Architecture Overview](overview.md) - Ports-and-adapters layout of annowltate, the Rust workspace crates, the frontend layers, and the checks that enforce each dependency rule.
- [PDF Engine (annowltate-pdf)](pdf-engine.md) - How annowltate-pdf runs pdfium on one actor thread for rendering and text, and edits file bytes with lopdf for annotations, forms, pages, metadata, redaction, OCR text and PDF/A.
- [Tauri Core, IPC and Authorization](tauri-core-and-ipc.md) - How src-tauri wires adapters into the app, exposes IPC commands and the owl:// tile protocol, authorizes file paths, tracks window ownership of documents and guards unsaved changes.
- [File Access, Settings and Watching](watch-and-persistence.md) - annowltate-watch is the only crate that touches the file system. It reads sources, writes atomically, stores settings, watches files for changes, installs OCR components safely and runs Ghostscript.
