# Fixture provenance

Files in this folder are listed in `SHA256SUMS`. Run `make fixtures-check` to verify them.
The full fixture table is in [testing.md](../docs/plan/testing.md#fixture-corpus).

## Third-party writers

| File | Writer | How it was made |
|---|---|---|
| `mupdf-annotated.pdf` | MuPDF, through the PyMuPDF binding | `python3 scripts/fixtures/mupdf_annotated.py fixtures/mupdf-annotated.pdf` in a virtual environment with PyMuPDF |
| `latex-annotated.pdf` | pdfTeX (`pdflatex`) | Build `scripts/fixtures/latex_annotated.tex`, then copy the PDF to this folder |
| `encrypted-aes256.pdf` | qpdf 12 | `qpdf --password=annowltate --decrypt encrypted.pdf plain.pdf`, then `qpdf --encrypt annowltate <owner> 256 -- plain.pdf encrypted-aes256.pdf` |

## Imitated writers

The files `annotated-acrobat.pdf`, `annotated-preview.pdf`, `annotated-okular.pdf`, `annotated-foxit.pdf`, and `annotated-zotero.pdf` imitate other readers. No such reader wrote them. They come from `scripts/fixtures/foreign_tools.py`.
