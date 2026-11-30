"""Write fixtures/mupdf-annotated.pdf with MuPDF, through the PyMuPDF binding. Not stdlib only.

Install PyMuPDF into a virtual environment, then run this script from the repository root:
  python3 -m venv target/fixture-venv && target/fixture-venv/bin/pip install pymupdf
  target/fixture-venv/bin/python scripts/fixtures/mupdf_annotated.py fixtures/mupdf-annotated.pdf
The file is written by MuPDF's annotation API, which also builds the appearance streams.
"""
import sys

import pymupdf


def main(path):
    doc = pymupdf.open()
    page = doc.new_page(width=612, height=792)
    page.insert_text((72, 100), "Annotated by MuPDF", fontsize=12, fontname="helv")

    def note(annot, author, text):
        annot.set_info(title=author, content=text)
        annot.update()

    hl = page.add_highlight_annot(pymupdf.Rect(72, 700, 220, 716))
    hl.set_colors(stroke=(1, 0.9, 0))
    note(hl, "MuPDF Reader", "Highlighted by MuPDF")

    ul = page.add_underline_annot(pymupdf.Rect(72, 660, 220, 676))
    note(ul, "MuPDF Reader", "Underlined by MuPDF")

    text = page.add_text_annot(pymupdf.Point(240, 700), "MuPDF note", icon="Note")
    note(text, "MuPDF Reader", "MuPDF note")

    ink = page.add_ink_annot([[(300, 560), (340, 600), (380, 565)]])
    ink.set_colors(stroke=(1, 0, 0))
    note(ink, "MuPDF Reader", "MuPDF ink")

    sq = page.add_rect_annot(pymupdf.Rect(72, 480, 172, 520))
    sq.set_colors(stroke=(0, 0, 1), fill=(1, 1, 0))
    note(sq, "MuPDF Reader", "MuPDF square")

    circle = page.add_circle_annot(pymupdf.Rect(200, 480, 300, 520))
    note(circle, "MuPDF Reader", "MuPDF circle")

    free = page.add_freetext_annot(pymupdf.Rect(72, 400, 300, 430), "MuPDF free text", fontsize=11)
    note(free, "MuPDF Reader", "MuPDF free text")

    doc.set_metadata({"producer": "MuPDF fixture", "title": "MuPDF annotated fixture"})
    doc.save(path, garbage=3, deflate=True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: mupdf_annotated.py OUTPUT.pdf")
    main(sys.argv[1])
