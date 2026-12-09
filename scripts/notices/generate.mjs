// Generates src/model/third-party-notices.json from cargo metadata, package-lock.json and the native
// components in `bundled`. Cargo and npm licence ids come from the metadata only. No network lookup.
// Native components are maintained by hand; their licence texts live in scripts/notices/licenses.
// Usage: node scripts/notices/generate.mjs [--check]
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
export const outFile = join(root, "src/model/third-party-notices.json");
export const lockFile = join(root, "package-lock.json");
export const licensesDir = join(root, "scripts/notices/licenses");

export const bundled = [
  { name: "Tesseract OCR (macOS)", version: "5.5.5", license: "Apache-2.0", source: "https://github.com/tesseract-ocr/tesseract/archive/refs/tags/5.5.5.tar.gz", licenseFile: "tesseract.txt" },
  { name: "Tesseract OCR (Windows)", version: "5.5.3", license: "Apache-2.0", source: "https://github.com/tesseract-ocr/tesseract/archive/refs/tags/5.5.3.tar.gz", licenseFile: "tesseract.txt" },
  { name: "Tesseract OCR (Linux)", version: "4.1.1", license: "Apache-2.0", source: "https://github.com/tesseract-ocr/tesseract/archive/refs/tags/4.1.1.tar.gz", licenseFile: "tesseract.txt" },
  { name: "Tesseract language data (tessdata_fast, 15 languages)", version: "tessdata_fast", license: "Apache-2.0", source: "https://github.com/tesseract-ocr/tessdata_fast/tree/87416418657359cb625c412a48b6e1d6d41c29bd", licenseFile: "tessdata-fast.txt" },
  { name: "Leptonica (macOS)", version: "1.87.0", license: "BSD-2-Clause", source: "https://github.com/DanBloomberg/leptonica/releases/download/1.87.0/leptonica-1.87.0.tar.gz", licenseFile: "leptonica.txt" },
  { name: "PDFium", version: "chromium/8179", license: "BSD-3-Clause", source: "https://pdfium.googlesource.com/pdfium/", licenseFile: "pdfium.txt" },
  { name: "libtiff", version: "4.7.2", license: "libtiff", source: "https://download.osgeo.org/libtiff/tiff-4.7.2.tar.gz", licenseFile: "libtiff.txt" },
  { name: "libjpeg-turbo", version: "3.2.1", license: "IJG AND Zlib AND BSD-3-Clause", source: "https://github.com/libjpeg-turbo/libjpeg-turbo/releases/download/3.2.1/libjpeg-turbo-3.2.1.tar.gz", licenseFile: "libjpeg-turbo.txt" },
  { name: "libpng", version: "1.6.59", license: "libpng-2.0", source: "https://downloads.sourceforge.net/project/libpng/libpng16/1.6.59/libpng-1.6.59.tar.xz", licenseFile: "libpng.txt" },
  { name: "libwebp (with libsharpyuv and libwebpmux)", version: "1.6.0", license: "BSD-3-Clause", source: "https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.6.0.tar.gz", licenseFile: "libwebp.txt" },
  { name: "OpenJPEG", version: "2.5.4", license: "BSD-2-Clause", source: "https://github.com/uclouvain/openjpeg/archive/refs/tags/v2.5.4.tar.gz", licenseFile: "openjpeg.txt" },
  { name: "giflib", version: "6.1.3", license: "MIT", source: "https://downloads.sourceforge.net/project/giflib/giflib-6.x/giflib-6.1.3.tar.gz", licenseFile: "giflib.txt" },
  { name: "libarchive", version: "3.8.11", license: "BSD-2-Clause", source: "https://www.libarchive.org/downloads/libarchive-3.8.11.tar.xz", licenseFile: "libarchive.txt" },
  { name: "Zstandard (libzstd)", version: "1.6.0", license: "(BSD-3-Clause OR GPL-2.0-only) AND BSD-2-Clause AND MIT", source: "https://github.com/meta/zstd/archive/refs/tags/v1.6.0.tar.gz", licenseFile: "zstd.txt" },
  { name: "LZ4", version: "1.11.1", license: "BSD-2-Clause", source: "https://github.com/lz4/lz4/archive/refs/tags/v1.11.1.tar.gz", licenseFile: "lz4.txt" },
  { name: "XZ Utils (liblzma)", version: "5.8.4", license: "0BSD", source: "https://github.com/tukaani-project/xz/releases/download/v5.8.4/xz-5.8.4.tar.gz", licenseFile: "xz.txt" },
  { name: "libb2 (BLAKE2)", version: "0.98.1", license: "CC0-1.0", source: "https://github.com/BLAKE2/libb2/releases/download/v0.98.1/libb2-0.98.1.tar.gz", licenseFile: "libb2.txt" },
];

const withLicenseText = ({ licenseFile, ...n }) => ({ ...n, licenseText: readFileSync(join(licensesDir, licenseFile), "utf8") });

const byNameVersion = (a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : a.version > b.version ? 1 : 0);

const licence = (name, version, license) => {
  if (!license) throw new Error(`no licence in metadata: ${name} ${version}`);
  return license;
};

export function cargoNotices(meta) {
  const members = new Set(meta.workspace_members);
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const shipped = new Set();
  const stack = [...members];
  while (stack.length) {
    const id = stack.pop();
    if (shipped.has(id)) continue;
    shipped.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      if (dep.dep_kinds.some((k) => k.kind !== "dev")) stack.push(dep.pkg);
    }
  }
  return meta.packages
    .filter((p) => shipped.has(p.id) && !members.has(p.id))
    .map((p) => ({ name: p.name, version: p.version, license: licence(p.name, p.version, p.license) }))
    .sort(byNameVersion);
}

export function npmNotices(lock) {
  return Object.entries(lock.packages)
    .filter(([path, p]) => path && !p.dev)
    .map(([path, p]) => {
      const name = path.slice(path.lastIndexOf("node_modules/") + "node_modules/".length);
      const license = typeof p.license === "object" ? p.license?.type : p.license;
      return { name, version: p.version, license: licence(name, p.version, license) };
    })
    .sort(byNameVersion);
}

export function buildNotices({ cargo, npm }) {
  return { bundled: bundled.map(withLicenseText), cargo, npm };
}

export const render = (notices) => `${JSON.stringify(notices, null, 2)}\n`;

export function readCargo() {
  const out = execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--manifest-path", join(root, "Cargo.toml")], {
    encoding: "utf8",
    maxBuffer: 1 << 28,
  });
  return JSON.parse(out);
}

export function generated() {
  return render(buildNotices({ cargo: cargoNotices(readCargo()), npm: npmNotices(JSON.parse(readFileSync(lockFile, "utf8"))) }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const text = generated();
  if (process.argv.includes("--check")) {
    if (readFileSync(outFile, "utf8") !== text) {
      console.error("third-party notices are stale: run node scripts/notices/generate.mjs");
      process.exit(1);
    }
  } else {
    writeFileSync(outFile, text);
  }
}
