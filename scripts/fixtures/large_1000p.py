"""Write a generated large PDF for the performance tests. Stdlib only, output is deterministic.

Usage: python3 scripts/fixtures/large_1000p.py <out_dir> [pages]

Writes <out_dir>/large-<pages>p.pdf. Default is 1000 pages. Each page is US Letter with
a Helvetica text block, 40 text lines, and vector rectangles and a line.
The output is not committed. The performance tests write it to target/fixtures.
"""
import os
import sys

PAGE_W, PAGE_H = 612, 792


def page_content(n, total):
    out = [b"BT /F1 14 Tf 72 740 Td (Page %d of %d) Tj ET" % (n, total)]
    for row in range(40):
        y = 700 - row * 16
        out.append(b"BT /F1 9 Tf 72 %d Td (Line %d on page %d: the quick brown fox jumps over the lazy dog) Tj ET" % (y, row + 1, n))
    for col in range(6):
        out.append(b"%d 80 60 %d re S" % (72 + col * 80, 40 + (n + col) % 60))
    out.append(b"0 0 1 RG 72 60 m 540 60 l S")
    return b"\n".join(out)


def build(total):
    objs = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        3: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    }
    kids = " ".join("%d 0 R" % (4 + 2 * i) for i in range(total))
    objs[2] = ("<< /Type /Pages /Kids [%s] /Count %d >>" % (kids, total)).encode()
    for i in range(total):
        pid, cid = 4 + 2 * i, 5 + 2 * i
        objs[pid] = (
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 %d %d] /Contents %d 0 R "
            "/Resources << /Font << /F1 3 0 R >> >> >>" % (PAGE_W, PAGE_H, cid)
        ).encode()
        data = page_content(i + 1, total)
        objs[cid] = b"<< /Length %d >>\nstream\n" % len(data) + data + b"\nendstream"
    return objs


def write(path, objs):
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    count = len(objs) + 1
    offs = [0] * count
    for oid in sorted(objs):
        offs[oid] = len(out)
        out += b"%d 0 obj\n%s\nendobj\n" % (oid, objs[oid])
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % count
    for oid in range(1, count):
        out += b"%010d 00000 n \n" % offs[oid]
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (count, xref)
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(out)
    os.replace(tmp, path)


def main(argv):
    if not 2 <= len(argv) <= 3:
        sys.exit(__doc__.strip())
    out_dir = argv[1]
    total = int(argv[2]) if len(argv) == 3 else 1000
    if total < 1:
        sys.exit("pages must be at least 1")
    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, "large-%dp.pdf" % total)
    write(path, build(total))
    print(path)


if __name__ == "__main__":
    main(sys.argv)
