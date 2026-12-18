# Files

- [Document Lifecycle](document-lifecycle.md) - How a document is opened, unlocked, reloaded after disk changes with conflict handling, restored from a session, moved between windows and closed.
- [Editing, Undo and Saving](editing-and-saving.md) - How annotation, markup, form, page and redaction edits become byte snapshots with undo and redo, how the dirty flag works, and how saving writes the file.
- [OCR and Downloadable Components](ocr-and-components.md) - How the Tesseract engine and language data are downloaded on demand with host allow-listing and hash checks, unpacked safely, and then used to add an invisible text layer to scanned pages.
- [SyncTeX Forward and Inverse Search](synctex.md) - How a LaTeX editor jumps to a PDF position (forward search) and how a click in the PDF opens the editor at the source line (inverse search), including the parser, argument handling and access checks.
