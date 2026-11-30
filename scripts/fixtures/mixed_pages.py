"""Write fixtures/mixed-pages.pdf. Stdlib only.

Four pages: A4 portrait, Letter, A3 landscape, and A4 with /Rotate 90.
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


def page(box, content, rotate=""):
    return f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {box}] {rotate}/Contents {content} 0 R /Resources << /Font << /F1 11 0 R >> >> >>"


objs = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 >>",
    page("595 842", 7),
    page("612 792", 8),
    page("1191 842", 9),
    page("595 842", 10, "/Rotate 90 "),
    ("", b"BT /F1 24 Tf 72 760 Td (Page 1: A4 portrait) Tj ET"),
    ("", b"BT /F1 24 Tf 72 700 Td (Page 2: Letter) Tj ET"),
    ("", b"BT /F1 24 Tf 72 500 Td (Page 3: A3 landscape) Tj ET"),
    ("", b"BT /F1 24 Tf 72 700 Td (Page 4: A4 rotated 90) Tj ET"),
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
]

root = sys.argv[1] if len(sys.argv) > 1 else "fixtures"
write(os.path.join(root, "mixed-pages.pdf"), objs)
