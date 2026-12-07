// Updater feed from one fragment per platform. Usage:
//   node scripts/ci/updater-json.mjs fragment <platform> <bundle-dir> <tag> <fragment.json>
//   node scripts/ci/updater-json.mjs merge <fragment-dir> <version> <asset-names.txt> <latest.json>
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";
import { PLATFORMS, feedErrors } from "./check-updater.mjs";

const SIGNATURE_SUFFIXES = {
  darwin: [".app.tar.gz.sig"],
  linux: [".AppImage.tar.gz.sig", ".AppImage.sig"],
  windows: [".nsis.zip.sig", ".exe.sig", ".msi.zip.sig", ".msi.sig"],
};

export function selectSignature(platform, files) {
  for (const suffix of SIGNATURE_SUFFIXES[platform.split("-")[0]] ?? []) {
    const matches = files.filter((file) => file.endsWith(suffix));
    if (matches.length > 1) throw new Error(`${platform}: several ${suffix} files`);
    if (matches.length === 1) return matches[0];
  }
  throw new Error(`${platform}: no updater signature file`);
}

export function releaseAssetName(localName, { productName, version, platform }) {
  const name = localName.endsWith(".app.tar.gz")
    ? `${productName}_${version}_${platform.endsWith("aarch64") ? "aarch64" : "x64"}.app.tar.gz`
    : localName;
  return name.replace(/[^a-zA-Z0-9_-]/g, ".");
}

export function fragmentFor({ platform, files, read, tag, repo, productName }) {
  const sig = selectSignature(platform, files);
  const localName = basename(sig, ".sig");
  const name = releaseAssetName(localName, { productName, version: tag.replace(/^v/, ""), platform });
  return { platform, url: `https://github.com/${repo}/releases/download/${tag}/${name}`, signature: read(sig) };
}

export function mergeFragments(fragments, { version, pubDate, assetNames }) {
  const errors = [];
  const platforms = {};
  for (const fragment of fragments) {
    if (!PLATFORMS.includes(fragment.platform)) {
      errors.push(`unknown platform ${fragment.platform}`);
      continue;
    }
    if (platforms[fragment.platform]) {
      errors.push(`${fragment.platform}: more than one fragment`);
      continue;
    }
    const name = fragment.url.split("/").pop();
    if (!assetNames.includes(name)) errors.push(`${fragment.platform}: ${name} is not a release asset`);
    platforms[fragment.platform] = { url: fragment.url, signature: fragment.signature };
  }
  const feed = { version, notes: "", pub_date: pubDate, platforms };
  return { feed, errors: [...errors, ...feedErrors(feed, version)] };
}

function listFiles(dir) {
  return readdirSync(dir, { recursive: true }).map(String);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [mode, ...args] = process.argv.slice(2);
  if (mode === "fragment") {
    const [platform, bundleDir, tag, out] = args;
    const productName = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).productName;
    const fragment = fragmentFor({
      platform,
      files: listFiles(bundleDir),
      read: (file) => readFileSync(join(bundleDir, file), "utf8"),
      tag,
      repo: process.env.GH_REPO,
      productName,
    });
    writeFileSync(out, JSON.stringify(fragment, null, 2));
  } else if (mode === "merge") {
    const [dir, version, assetsFile, out] = args;
    const fragments = listFiles(dir)
      .filter((file) => file.endsWith(".json"))
      .map((file) => JSON.parse(readFileSync(join(dir, file), "utf8")));
    const assetNames = readFileSync(assetsFile, "utf8").split("\n").filter(Boolean);
    const { feed, errors } = mergeFragments(fragments, { version, pubDate: new Date().toISOString(), assetNames });
    for (const e of errors) console.error(`::error::${e}`);
    if (errors.length) process.exit(1);
    writeFileSync(out, JSON.stringify(feed, null, 2));
  } else {
    console.error(`::error::unknown mode: ${mode}`);
    process.exit(1);
  }
}
