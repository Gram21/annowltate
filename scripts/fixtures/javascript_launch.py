"""Write fixtures/javascript-launch.pdf: OpenAction JavaScript, Launch action, URI links. Stdlib only."""
import sys

objs = [
    "<< /Type /Catalog /Pages 2 0 R /OpenAction 5 0 R /Names << /JavaScript << /Names [(init) 5 0 R] >> >> >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [6 0 R 7 0 R 8 0 R] >>",
    None,
    "<< /S /JavaScript /JS (app.alert\\('owned'\\);) >>",
    "<< /Type /Annot /Subtype /Link /Rect [10 10 60 40] /A << /S /Launch /F (calc.exe) >> >>",
    "<< /Type /Annot /Subtype /Link /Rect [70 10 120 40] /A << /S /URI /URI (http://example.invalid/) >> >>",
    "<< /Type /Annot /Subtype /Link /Rect [130 10 190 40] /A << /S /URI /URI (file:///etc/passwd) >> >>",
]
stream = b"0 0 1 rg 10 100 100 50 re f"
out = bytearray(b"%PDF-1.7\n")
offs = []
for i, body in enumerate(objs, 1):
    offs.append(len(out))
    if body is None:
        out += b"4 0 obj\n<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream\nendobj\n"
    else:
        out += b"%d 0 obj\n%s\nendobj\n" % (i, body.encode())
xref = len(out)
out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
for o in offs:
    out += b"%010d 00000 n \n" % o
out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
open(sys.argv[1] if len(sys.argv) > 1 else "fixtures/javascript-launch.pdf", "wb").write(out)
