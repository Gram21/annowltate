// Fills the engine entries of src-tauri/ocr-components.json from the Tesseract archives of one release build.
// Each archive is vendor/tesseract/tesseract-<key>.tar.gz with its engine version in tesseract-<key>.version
// (written by scripts/tesseract/vendor.sh). The release workflow runs this before tauri-action, so each
// installer carries the hash of the archive that its own job uploads. Language entries are not changed.
// Usage: node scripts/ocr/make-manifest.mjs --tag v1.2.3 --dir vendor/tesseract
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
export const manifestFile = join(root, "src-tauri/ocr-components.json");
export const repo = "Gram21/annowltate";
const archiveName = /^tesseract-([a-z0-9_-]+)\.tar\.gz$/;
const tagPattern = /^v[0-9][0-9A-Za-z.+-]*$/;

export function buildManifest(manifest, archives, tag) {
  if (!tagPattern.test(tag)) throw new Error(`bad release tag: ${tag}`);
  const engine = { ...manifest.engine };
  for (const { key, bytes, version } of archives) {
    if (!engine[key]) throw new Error(`no engine entry for platform ${key}`);
    if (!version) throw new Error(`no engine version for platform ${key}`);
    engine[key] = {
      ...engine[key],
      version,
      url: `https://github.com/${repo}/releases/download/${tag}/tesseract-${key}.tar.gz`,
      size: bytes.length,
      sha256: createHash("sha256").update(bytes).digest("hex"),
    };
  }
  return { ...manifest, engine };
}

export function archivesIn(dir) {
  return readdirSync(dir)
    .map((name) => archiveName.exec(name))
    .filter(Boolean)
    .map(([file, key]) => {
      const versionFile = join(dir, `tesseract-${key}.version`);
      return {
        key,
        bytes: readFileSync(join(dir, file)),
        version: existsSync(versionFile) ? readFileSync(versionFile, "utf8").trim() : "",
      };
    });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const arg = (name) => {
    const i = process.argv.indexOf(name);
    return i > 0 ? process.argv[i + 1] : undefined;
  };
  const dir = arg("--dir");
  const tag = arg("--tag");
  if (!dir || !tag) throw new Error("usage: make-manifest.mjs --tag <tag> --dir <folder>");
  const archives = archivesIn(dir);
  if (archives.length === 0) throw new Error(`no tesseract-*.tar.gz in ${dir}`);
  const manifest = JSON.parse(readFileSync(manifestFile, "utf8"));
  writeFileSync(manifestFile, `${JSON.stringify(buildManifest(manifest, archives, tag), null, 2)}\n`);
  for (const a of archives) console.log(`${a.key} ${a.version} ${a.bytes.length} bytes`);
}
