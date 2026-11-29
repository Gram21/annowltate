"""Write fixtures/metadata.pdf. Stdlib only.

Tagged (MarkInfo /Marked true), claims PDF/A-2b in XMP, and Info Title differs from XMP dc:title.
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


xmp = (
    b'<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>\n'
    b'<x:xmpmeta xmlns:x="adobe:ns:meta/">\n'
    b'<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">\n'
    b'<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:pdfaid="http://www.aiim.org/pdfa/ns/id/">\n'
    b'<dc:title><rdf:Alt><rdf:li xml:lang="x-default">XMP title</rdf:li></rdf:Alt></dc:title>\n'
    b'<dc:creator><rdf:Seq><rdf:li>XMP author</rdf:li></rdf:Seq></dc:creator>\n'
    b'<pdfaid:part>2</pdfaid:part>\n'
    b'<pdfaid:conformance>B</pdfaid:conformance>\n'
    b'</rdf:Description>\n'
    b'</rdf:RDF>\n'
    b'</x:xmpmeta>\n'
    b'<?xpacket end="w"?>'
)

objs = [
    "<< /Type /Catalog /Pages 3 0 R /MarkInfo << /Marked true >> /Metadata 6 0 R >>",
    "<< /Title (Info title) /Author (Fixture) /Producer (metadata.py) >>",
    "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 300 200] /Contents 5 0 R >>",
    ("", b"BT /F1 12 Tf 20 100 Td (Metadata fixture) Tj ET"),
    ("/Type /Metadata /Subtype /XML", xmp),
]

root = sys.argv[1] if len(sys.argv) > 1 else "fixtures"
write(os.path.join(root, "metadata.pdf"), objs)
