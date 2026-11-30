"""Write fixtures/scanned-en-de.pdf and fixtures/scanned-en-de.txt.

Two Letter pages at 300 dpi. Each page is one 8-bit gray image with no text layer.
Pillow renders the text. The PDF is written with the standard library.
Needs Pillow and a TrueType font with German umlauts. Default: macOS Arial.
Usage: python3 scripts/fixtures/scanned_en_de.py [fixtures-dir] [font.ttf]
"""
import os
import sys
import zlib

from PIL import Image, ImageDraw, ImageFont

DPI = 300
WIDTH, HEIGHT = int(8.5 * DPI), 11 * DPI
MARGIN = 300
FONT_SIZE = 56
LINE = 110
DEFAULT_FONT = "/System/Library/Fonts/Supplemental/Arial.ttf"

PAGES = [
    [
        "Annowltate reads scanned documents.",
        "Optical character recognition adds an invisible text layer.",
        "Each recognized word keeps its position on the page.",
        "Tesseract runs on the local computer, not in the cloud.",
        "Accuracy depends on resolution, contrast and font size.",
    ],
    [
        "Annowltate liest eingescannte Dokumente.",
        "Die Texterkennung ergänzt eine unsichtbare Textebene.",
        "Jedes erkannte Wort behält seine Position auf der Seite.",
        "Größe, Übersicht und Prüfung bleiben gut lesbar.",
        "Die Erkennung läuft ohne Netzwerkzugriff.",
    ],
]


def render(lines, font):
    img = Image.new("L", (WIDTH, HEIGHT), 255)
    draw = ImageDraw.Draw(img)
    for i, line in enumerate(lines):
        draw.text((MARGIN, MARGIN + i * LINE), line, font=font, fill=0)
    return img.tobytes()


def stream(entries, data):
    return b"<< %s /Length %d >>\nstream\n" % (entries, len(data)) + data + b"\nendstream"


def write(path, objs):
    out = bytearray(b"%PDF-1.7\n")
    offs = []
    for i, body in enumerate(objs, 1):
        offs.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (i, body)
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for o in offs:
        out += b"%010d 00000 n \n" % o
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
    open(path, "wb").write(out)


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else "fixtures"
    font = ImageFont.truetype(sys.argv[2] if len(sys.argv) > 2 else DEFAULT_FONT, FONT_SIZE)
    objs = [b"<< /Type /Catalog /Pages 2 0 R >>", b""]
    kids = []
    for lines in PAGES:
        page, content, image = len(objs) + 1, len(objs) + 2, len(objs) + 3
        kids.append(b"%d 0 R" % page)
        objs.append(
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            b"/Resources << /XObject << /Im0 %d 0 R >> >> /Contents %d 0 R >>" % (image, content)
        )
        objs.append(stream(b"", b"q 612 0 0 792 0 0 cm /Im0 Do Q"))
        objs.append(
            stream(
                b"/Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceGray "
                b"/BitsPerComponent 8 /Filter /FlateDecode" % (WIDTH, HEIGHT),
                zlib.compress(render(lines, font), 9),
            )
        )
    objs[1] = b"<< /Type /Pages /Kids [%s] /Count %d >>" % (b" ".join(kids), len(PAGES))
    write(os.path.join(root, "scanned-en-de.pdf"), objs)
    with open(os.path.join(root, "scanned-en-de.txt"), "w", encoding="utf-8") as f:
        f.write("\n\n".join("\n".join(lines) for lines in PAGES) + "\n")


main()
