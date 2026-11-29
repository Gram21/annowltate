"""Write fixtures/pdfa-candidate-unembedded.pdf and fixtures/pdfa-candidate-embedded.pdf. Stdlib only.

unembedded: Helvetica not embedded, transparency group, document JavaScript.
embedded: Type 3 font, RGB image with Interpolate, link without print flag, Info dates.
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
    out += b"trailer\n<< /Size %d /Root 1 0 R /Info 2 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
    open(path, "wb").write(out)


unembedded = [
    "<< /Type /Catalog /Pages 3 0 R /Names << /JavaScript << /Names [(init) 6 0 R] >> >> >>",
    "<< /Title (Unembedded candidate) /Producer (pdfa_candidates.py) >>",
    "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 300 200] /Contents 5 0 R"
    " /Group << /S /Transparency /CS /DeviceRGB >>"
    " /Resources << /Font << /F1 7 0 R >> /ExtGState << /G1 << /ca 0.5 >> >> >> >>",
    ("", b"BT /F1 24 Tf 20 120 Td (Not embedded) Tj ET /G1 gs 0 0 1 rg 20 20 120 60 re f"),
    "<< /S /JavaScript /JS (app.alert\\('hi'\\);) >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
]

embedded = [
    "<< /Type /Catalog /Pages 3 0 R >>",
    "<< /Title (Embedded candidate) /Author (Fixture) /CreationDate (D:20240102030405+01'00')"
    " /ModDate (D:20240102) /Producer (pdfa_candidates.py) >>",
    "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 300 200] /Contents 5 0 R /Annots [9 0 R]"
    " /Resources << /Font << /F1 6 0 R >> /XObject << /Im1 8 0 R >> >> >>",
    ("", b"BT /F1 40 Tf 20 120 Td (AAA) Tj ET 1 0 0 rg 20 20 60 60 re f q 60 0 0 60 120 20 cm /Im1 Do Q"),
    "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] /FontMatrix [0.001 0 0 0.001 0 0]"
    " /CharProcs << /square 7 0 R >> /Encoding << /Type /Encoding /Differences [65 /square] >>"
    " /FirstChar 65 /LastChar 65 /Widths [800] /Resources << >> >>",
    ("", b"800 0 0 0 750 750 d1 0 0 750 750 re f"),
    ("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate true",
     bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])),
    "<< /Type /Annot /Subtype /Link /Rect [20 20 80 80] /Border [0 0 0] /A << /S /URI /URI (https://example.invalid/) >> >>",
]

root = sys.argv[1] if len(sys.argv) > 1 else "fixtures"
write(os.path.join(root, "pdfa-candidate-unembedded.pdf"), unembedded)
write(os.path.join(root, "pdfa-candidate-embedded.pdf"), embedded)
