"""Write fixtures/annotated-{acrobat,preview,okular,foxit,zotero}.pdf. Stdlib only.

Each file has one Letter page. Its annotation dictionaries imitate the idioms of one reader:
Acrobat uses /Popup and /IRT replies, Preview uses shapes with /IC, Okular uses /FreeTextCallout,
Foxit uses /FreeTextTypeWriter and replies, Zotero exports highlights and a note with a popup.
"""
import os
import sys


def write(path, objs):
    out = bytearray(b"%PDF-1.7\n")
    offs = []
    for i, body in enumerate(objs, 1):
        offs.append(len(out))
        if isinstance(body, tuple):
            head, data = body
            out += b"%d 0 obj\n<< %s /Length %d >>\nstream\n" % (i, head.encode(), len(data)) + data + b"\nendstream\nendobj\n"
        else:
            out += b"%d 0 obj\n%s\nendobj\n" % (i, body.encode())
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for o in offs:
        out += b"%010d 00000 n \n" % o
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
    open(path, "wb").write(out)


def page_file(path, annots):
    numbers = {name: 6 + i for i, (name, _) in enumerate(annots)}
    refs = {name: f"{num} 0 R" for name, num in numbers.items()}
    annot_refs = " ".join(f"{num} 0 R" for num in numbers.values())
    objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> /Annots [{annot_refs}] >>",
        ("", b"BT /F1 12 Tf 72 740 Td (Annotated by another reader) Tj ET"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ] + [template.format(**refs) for _, template in annots]
    write(path, objs)


ACROBAT = [
    ("hl", "<< /Type /Annot /Subtype /Highlight /Rect [72 700 220 716] /QuadPoints [72 716 220 716 72 700 220 700] /C [1 1 0] /CA 1 /T (Reviewer A) /Contents (Check this claim) /M (D:20250301100000Z) /NM (acro-hl-1) /Popup {pop} /F 4 >>"),
    ("pop", "<< /Type /Annot /Subtype /Popup /Parent {hl} /Open false /Rect [240 680 400 740] /F 0 >>"),
    ("reply", "<< /Type /Annot /Subtype /Text /Rect [402 700 418 716] /Name /Comment /T (Reviewer B) /Contents (Agreed) /IRT {hl} /RT /R /M (D:20250301110000Z) /NM (acro-reply-1) /C [1 1 0] /F 4 >>"),
    ("note", "<< /Type /Annot /Subtype /Text /Rect [72 600 90 618] /Name /Note /T (Reviewer A) /Contents (Sticky note) /Open false /F 4 >>"),
    ("ink", "<< /Type /Annot /Subtype /Ink /Rect [300 560 400 620] /InkList [[310 570 350 610 390 575]] /C [1 0 0] /BS << /W 2 >> /T (Reviewer A) /Contents (Ink mark) /F 4 >>"),
    ("stamp", "<< /Type /Annot /Subtype /Stamp /Rect [72 480 220 520] /Name /Approved /T (Reviewer B) /Contents (Approved) /F 4 >>"),
]

PREVIEW = [
    ("hl", "<< /Type /Annot /Subtype /Highlight /Rect [72 700 200 716] /QuadPoints [72 716 200 716 72 700 200 700] /C [1 0.9 0] /CA 0.5 /T (Preview Reader) /Contents (Highlighted in Preview) /M (D:20250302100000Z) /F 4 >>"),
    ("ul", "<< /Type /Annot /Subtype /Underline /Rect [72 660 200 676] /QuadPoints [72 676 200 676 72 660 200 660] /C [0 0 1] /T (Preview Reader) /Contents (Underlined) /F 4 >>"),
    ("note", "<< /Type /Annot /Subtype /Text /Rect [220 700 238 718] /Name /Note /T (Preview Reader) /Contents (Preview note) /Open false /F 4 >>"),
    ("sq", "<< /Type /Annot /Subtype /Square /Rect [72 580 172 620] /C [1 0 0] /IC [1 1 0] /BS << /W 2 >> /T (Preview Reader) /F 4 >>"),
    ("ci", "<< /Type /Annot /Subtype /Circle /Rect [200 580 300 620] /C [0 0 1] /BS << /W 2 >> /T (Preview Reader) /Contents (Circle) /F 4 >>"),
]

OKULAR = [
    ("hl", "<< /Type /Annot /Subtype /Highlight /Rect [72 700 200 716] /QuadPoints [72 716 200 716 72 700 200 700] /C [0 1 0] /T (Okular User) /Contents (Okular highlight) /NM (okular-hl-1) /M (D:20250303100000Z) /F 4 >>"),
    ("note", "<< /Type /Annot /Subtype /Text /Rect [220 700 238 718] /Name /Note /T (Okular User) /Contents (Okular note) /Open false /F 4 >>"),
    ("inline", "<< /Type /Annot /Subtype /FreeText /Rect [72 640 260 670] /IT /FreeTextCallout /DA (/Helv 12 Tf 0 g) /Contents (Inline note) /T (Okular User) /F 4 >>"),
    ("ink", "<< /Type /Annot /Subtype /Ink /Rect [320 600 420 660] /InkList [[330 610 360 650 410 620]] /C [0 0.5 0] /BS << /W 3 >> /T (Okular User) /Contents (Okular ink) /F 4 >>"),
]

FOXIT = [
    ("hl", "<< /Type /Annot /Subtype /Highlight /Rect [72 700 200 716] /QuadPoints [72 716 200 716 72 700 200 700] /C [1 1 0] /T (Foxit Reviewer) /Contents (Foxit highlight) /F 4 >>"),
    ("reply", "<< /Type /Annot /Subtype /Text /Rect [220 700 236 716] /Name /Comment /T (Foxit Editor) /Contents (Foxit reply) /IRT {hl} /RT /R /F 4 >>"),
    ("tw", "<< /Type /Annot /Subtype /FreeText /Rect [72 640 260 670] /IT /FreeTextTypeWriter /DA (/Helv 12 Tf 0 g) /Contents (Typewriter text) /T (Foxit Reviewer) /F 4 >>"),
    ("sq", "<< /Type /Annot /Subtype /Square /Rect [72 580 172 620] /C [1 0 0] /BS << /W 2 >> /T (Foxit Reviewer) /F 4 >>"),
    ("ci", "<< /Type /Annot /Subtype /Circle /Rect [200 580 300 620] /C [0 0 1] /BS << /W 2 >> /T (Foxit Reviewer) /F 4 >>"),
    ("ln", "<< /Type /Annot /Subtype /Line /Rect [320 580 420 620] /L [320 580 420 620] /C [0 0 0] /BS << /W 1 >> /T (Foxit Reviewer) /F 4 >>"),
]

ZOTERO = [
    ("hl1", "<< /Type /Annot /Subtype /Highlight /Rect [72 700 200 716] /QuadPoints [72 716 200 716 72 700 200 700] /C [1 0.8 0.4] /T (Zotero User) /Contents (Zotero highlight one) /F 4 >>"),
    ("hl2", "<< /Type /Annot /Subtype /Highlight /Rect [72 660 200 676] /QuadPoints [72 676 200 676 72 660 200 660] /C [0.6 1 0.6] /T (Zotero User) /Contents (Zotero highlight two) /F 4 >>"),
    ("note", "<< /Type /Annot /Subtype /Text /Rect [220 700 238 718] /Name /Note /T (Zotero User) /Contents (Zotero note) /Popup {pop} /Open false /F 4 >>"),
    ("pop", "<< /Type /Annot /Subtype /Popup /Parent {note} /Open false /Rect [240 640 400 700] /F 0 >>"),
]

root = sys.argv[1] if len(sys.argv) > 1 else "fixtures"
for tool, annots in [("acrobat", ACROBAT), ("preview", PREVIEW), ("okular", OKULAR), ("foxit", FOXIT), ("zotero", ZOTERO)]:
    page_file(os.path.join(root, f"annotated-{tool}.pdf"), annots)
