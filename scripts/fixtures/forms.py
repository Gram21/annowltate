"""Write AcroForm and annotation fixtures into fixtures/. Stdlib only.

acroform.pdf: text, multiline text, check box, radio group, combo box, list box, signature field.
acroform-needappearances.pdf: acroform.pdf with /NeedAppearances true and no /AP on text and choice fields.
acroform-buttons-needappearances.pdf: check box, radio group and push button with /NeedAppearances true and no /AP.
xfa-stub.pdf: AcroForm with a synthetic /XFA entry and one text field.
annotated-foreign.pdf: one annotation per supported subtype and a FileAttachment, all with /T Other.
"""
import os
import sys


class Pdf:
    def __init__(self):
        self.objs = {}
        self.count = 0

    def new(self):
        self.count += 1
        return self.count

    def put(self, num, body):
        self.objs[num] = body

    def add(self, body):
        num = self.new()
        self.put(num, body)
        return num

    def stream(self, num, head, data):
        self.objs[num] = (head, data)

    def save(self, path, root):
        out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
        offs = []
        for num in range(1, self.count + 1):
            offs.append(len(out))
            body = self.objs[num]
            if isinstance(body, tuple):
                head, data = body
                out += f"{num} 0 obj\n<< {head} /Length {len(data)} >>\nstream\n".encode() + data + b"\nendstream\nendobj\n"
            else:
                out += f"{num} 0 obj\n{body}\nendobj\n".encode()
        xref = len(out)
        out += f"xref\n0 {self.count + 1}\n0000000000 65535 f \n".encode()
        for o in offs:
            out += f"{o:010d} 00000 n \n".encode()
        out += f"trailer\n<< /Size {self.count + 1} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
        open(path, "wb").write(out)


def acroform(path, need_appearances):
    p = Pdf()
    cat, pages, page, form, helv, contents = p.new(), p.new(), p.new(), p.new(), p.new(), p.new()
    p.put(helv, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    p.stream(contents, "", b"BT /Helv 14 Tf 72 760 Td (Test form) Tj ET")
    resources = f"<< /Font << /Helv {helv} 0 R >> >>"

    def text_ap(value, w, h):
        n = p.new()
        p.stream(n, f"/Type /XObject /Subtype /Form /BBox [0 0 {w} {h}] /Resources {resources}",
                 f"/Tx BMC BT /Helv 10 Tf 0 g 2 {h / 2 - 3} Td ({value}) Tj ET EMC".encode())
        return n

    def box_ap(on):
        yes, off = p.new(), p.new()
        p.stream(yes, "/Type /XObject /Subtype /Form /BBox [0 0 20 20]", b"0 g 4 4 12 12 re f")
        p.stream(off, "/Type /XObject /Subtype /Form /BBox [0 0 20 20]", b"")
        return f"<< /N << /{on} {yes} 0 R /Off {off} 0 R >> >>"

    name = p.new()
    remarks = p.new()
    agree = p.new()
    color = p.new()
    red, blue = p.new(), p.new()
    size = p.new()
    tags = p.new()
    sig = p.new()

    p.put(name, f"<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /P {page} 0 R /Rect [72 700 300 720] /DA (/Helv 10 Tf 0 g) /V (Prefilled) /DV (Default)"
          + ("" if need_appearances else f" /AP << /N {text_ap('Prefilled', 228, 20)} 0 R >>") + " >>")
    p.put(remarks, f"<< /Type /Annot /Subtype /Widget /FT /Tx /T (remarks) /Ff 4096 /F 4 /P {page} 0 R /Rect [72 620 300 680] /DA (/Helv 10 Tf 0 g) /V (First line)"
          + ("" if need_appearances else f" /AP << /N {text_ap('First line', 228, 60)} 0 R >>") + " >>")
    p.put(agree, f"<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /F 4 /P {page} 0 R /Rect [72 580 92 600] /AS /Off /V /Off"
          + f" /DV /Off /AP {box_ap('Yes')} >>")
    p.put(red, f"<< /Type /Annot /Subtype /Widget /Parent {color} 0 R /F 4 /P {page} 0 R /Rect [72 540 92 560] /AS /Off /AP {box_ap('Red')} >>")
    p.put(blue, f"<< /Type /Annot /Subtype /Widget /Parent {color} 0 R /F 4 /P {page} 0 R /Rect [120 540 140 560] /AS /Off /AP {box_ap('Blue')} >>")
    p.put(color, f"<< /FT /Btn /Ff 32768 /T (color) /Kids [{red} 0 R {blue} 0 R] /V /Off /DV /Off >>")
    p.put(size, f"<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /T (size) /F 4 /P {page} 0 R /Rect [72 480 200 500] /DA (/Helv 10 Tf 0 g) /Opt [(Small) (Medium) (Large)] /V (Medium)"
          + ("" if need_appearances else f" /AP << /N {text_ap('Medium', 128, 20)} 0 R >>") + " >>")
    p.put(tags, f"<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 0 /T (tags) /F 4 /P {page} 0 R /Rect [72 380 200 460] /DA (/Helv 10 Tf 0 g) /Opt [(One) (Two) (Three)] /V (Two)"
          + ("" if need_appearances else f" /AP << /N {text_ap('Two', 128, 80)} 0 R >>") + " >>")
    p.put(sig, f"<< /Type /Annot /Subtype /Widget /FT /Sig /T (sig) /F 4 /P {page} 0 R /Rect [72 300 250 340] >>")

    widgets = [name, remarks, agree, red, blue, size, tags, sig]
    p.put(page, f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Contents {contents} 0 R /Resources {resources} /Annots [{' '.join(f'{w} 0 R' for w in widgets)}] >>")
    p.put(pages, f"<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>")
    need = " /NeedAppearances true" if need_appearances else ""
    p.put(form, f"<< /Fields [{name} 0 R {remarks} 0 R {agree} 0 R {color} 0 R {size} 0 R {tags} 0 R {sig} 0 R] /DR << /Font << /Helv {helv} 0 R >> >> /DA (/Helv 0 Tf 0 g){need} >>")
    p.put(cat, f"<< /Type /Catalog /Pages {pages} 0 R /AcroForm {form} 0 R >>")
    p.save(path, cat)


def buttons_needappearances(path):
    p = Pdf()
    cat, pages, page, form, helv, contents = p.new(), p.new(), p.new(), p.new(), p.new(), p.new()
    p.put(helv, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    p.stream(contents, "", b"BT /Helv 14 Tf 72 760 Td (Button fields) Tj ET")
    agree, color, red, blue, send = p.new(), p.new(), p.new(), p.new(), p.new()
    p.put(agree, f"<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /F 4 /P {page} 0 R /Rect [72 580 92 600] /AS /Off /V /Off >>")
    p.put(red, f"<< /Type /Annot /Subtype /Widget /Parent {color} 0 R /F 4 /P {page} 0 R /Rect [72 540 92 560] /AS /Off >>")
    p.put(blue, f"<< /Type /Annot /Subtype /Widget /Parent {color} 0 R /F 4 /P {page} 0 R /Rect [120 540 140 560] /AS /Off >>")
    p.put(color, f"<< /FT /Btn /Ff 32768 /T (color) /Kids [{red} 0 R {blue} 0 R] /V /Off >>")
    p.put(send, f"<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (send) /F 4 /P {page} 0 R /Rect [72 500 172 524] /MK << /CA (Send) >> >>")
    widgets = [agree, red, blue, send]
    p.put(page, f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Contents {contents} 0 R /Resources << /Font << /Helv {helv} 0 R >> >> /Annots [{' '.join(f'{w} 0 R' for w in widgets)}] >>")
    p.put(pages, f"<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>")
    p.put(form, f"<< /Fields [{agree} 0 R {color} 0 R {send} 0 R] /DR << /Font << /Helv {helv} 0 R >> >> /DA (/Helv 0 Tf 0 g) /NeedAppearances true >>")
    p.put(cat, f"<< /Type /Catalog /Pages {pages} 0 R /AcroForm {form} 0 R >>")
    p.save(path, cat)


def xfa_stub(path):
    p = Pdf()
    cat, pages, page, form, helv, contents, xfa, name = (p.new() for _ in range(8))
    p.put(helv, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    p.stream(contents, "", b"BT /Helv 14 Tf 72 760 Td (XFA stub) Tj ET")
    p.stream(xfa, "", b'<xdp:xdp xmlns:xdp="http://ns.adobe.com/xdp/"><template xmlns="http://www.xfa.org/schema/xfa-template/3.3/"/></xdp:xdp>')
    p.put(name, f"<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /P {page} 0 R /Rect [72 700 300 720] /DA (/Helv 10 Tf 0 g) >>")
    p.put(page, f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Contents {contents} 0 R /Resources << /Font << /Helv {helv} 0 R >> >> /Annots [{name} 0 R] >>")
    p.put(pages, f"<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>")
    p.put(form, f"<< /Fields [{name} 0 R] /DA (/Helv 0 Tf 0 g) /XFA [(template) {xfa} 0 R] >>")
    p.put(cat, f"<< /Type /Catalog /Pages {pages} 0 R /AcroForm {form} 0 R >>")
    p.save(path, cat)


def ellipse(x, y, w, h):
    k = 0.5523
    cx, cy, rx, ry = x + w / 2, y + h / 2, w / 2, h / 2
    return (f"{cx + rx} {cy} m {cx + rx} {cy + k * ry} {cx + k * rx} {cy + ry} {cx} {cy + ry} c "
            f"{cx - k * rx} {cy + ry} {cx - rx} {cy + k * ry} {cx - rx} {cy} c "
            f"{cx - rx} {cy - k * ry} {cx - k * rx} {cy - ry} {cx} {cy - ry} c "
            f"{cx + k * rx} {cy - ry} {cx + rx} {cy - k * ry} {cx + rx} {cy} c h S").encode()


def annotated_foreign(path):
    p = Pdf()
    cat, pages, page, helv, contents = p.new(), p.new(), p.new(), p.new(), p.new()
    p.put(helv, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    p.stream(contents, "", b"BT /Helv 14 Tf 72 760 Td (Foreign annotations) Tj ET")
    rect_ap, ellipse_ap, attachment = p.new(), p.new(), p.new()
    p.stream(rect_ap, "/Type /XObject /Subtype /Form /BBox [0 0 100 40]", b"1 0 0 RG 2 w 1 1 98 38 re S")
    p.stream(ellipse_ap, "/Type /XObject /Subtype /Form /BBox [0 0 100 40]", ellipse(1, 1, 98, 38))
    p.stream(attachment, "/Type /EmbeddedFile", b"attached note\n")
    annots = [
        "<< /Type /Annot /Subtype /Highlight /Rect [72 700 200 715] /QuadPoints [72 715 200 715 72 700 200 700] /C [1 1 0] /T (Other) /Contents (Highlighted) /F 4 >>",
        "<< /Type /Annot /Subtype /Text /Rect [220 700 240 720] /Contents (Sticky note) /T (Other) /Name /Note /Open false /F 4 >>",
        "<< /Type /Annot /Subtype /FreeText /Rect [72 640 250 670] /Contents (Free text) /DA (/Helv 12 Tf 0 g) /T (Other) /F 4 >>",
        f"<< /Type /Annot /Subtype /Square /Rect [72 580 172 620] /C [1 0 0] /BS << /W 2 >> /T (Other) /F 4 /AP << /N {rect_ap} 0 R >> >>",
        f"<< /Type /Annot /Subtype /Circle /Rect [200 580 300 620] /C [0 0 1] /BS << /W 2 >> /T (Other) /F 4 /AP << /N {ellipse_ap} 0 R >> >>",
        "<< /Type /Annot /Subtype /Ink /Rect [320 640 420 700] /InkList [[330 650 360 690 410 660]] /C [0 0.5 0] /T (Other) /F 4 >>",
        "<< /Type /Annot /Subtype /Link /Rect [72 520 200 540] /Border [0 0 0] /A << /S /URI /URI (https://example.invalid/) >> /T (Other) /F 4 >>",
        f"<< /Type /Annot /Subtype /FileAttachment /Rect [320 520 336 536] /Name /PushPin /T (Other) /F 4 /FS << /Type /Filespec /F (note.txt) /EF << /F {attachment} 0 R >> >> >>",
    ]
    refs = [p.add(a) for a in annots]
    p.put(page, f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Contents {contents} 0 R /Resources << /Font << /Helv {helv} 0 R >> >> /Annots [{' '.join(f'{r} 0 R' for r in refs)}] >>")
    p.put(pages, f"<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>")
    p.put(cat, f"<< /Type /Catalog /Pages {pages} 0 R >>")
    p.save(path, cat)


root = sys.argv[1] if len(sys.argv) > 1 else "fixtures"
acroform(os.path.join(root, "acroform.pdf"), False)
acroform(os.path.join(root, "acroform-needappearances.pdf"), True)
buttons_needappearances(os.path.join(root, "acroform-buttons-needappearances.pdf"))
xfa_stub(os.path.join(root, "xfa-stub.pdf"))
annotated_foreign(os.path.join(root, "annotated-foreign.pdf"))
