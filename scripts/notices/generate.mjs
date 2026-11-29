// Generates src/model/third-party-notices.json from cargo metadata and package-lock.json.
// Licence ids come from the metadata only. No registry or network lookup.
// Usage: node scripts/notices/generate.mjs [--check]
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
export const outFile = join(root, "src/model/third-party-notices.json");
export const lockFile = join(root, "package-lock.json");

export const bundled = [
  { name: "Tesseract OCR", version: "5.5.5", license: "Apache-2.0" },
  { name: "Tesseract language data (eng, deu)", version: "tessdata_fast", license: "Apache-2.0" },
  { name: "Leptonica", version: "1.87.0", license: "BSD-2-Clause" },
  { name: "PDFium", version: "chromium/8179", license: "BSD-3-Clause" },
];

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
  return { bundled, cargo, npm };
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
