import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

const tracked = (...paths) => execFileSync("git", ["ls-files", ...paths], { encoding: "utf8" }).split("\n").filter(Boolean);
const read = (f) => readFileSync(f, "utf8");

test("REQ-NFR-140 REQ-NFR-150 web sources contain no network or telemetry call", () => {
  const files = tracked("src").filter((f) => /\.(ts|tsx)$/.test(f) && !/\.test\./.test(f));
  expect(files.length).toBeGreaterThan(10);
  for (const f of files) expect(read(f), f).not.toMatch(/\bfetch\((?!`\$\{tileBase\}\/)|XMLHttpRequest|WebSocket|EventSource|sendBeacon/);
});

test("REQ-NFR-140 REQ-NFR-150 Rust manifests declare no telemetry crate and no http client outside the app crate", () => {
  const manifests = tracked("Cargo.toml", "crates", "src-tauri").filter((f) => f.endsWith("Cargo.toml"));
  expect(manifests.length).toBeGreaterThan(3);
  for (const f of manifests) {
    expect(read(f), f).not.toMatch(/^\s*(sentry[\w-]*|posthog[\w-]*|tauri-plugin-(http|log))\s*=/m);
    if (f !== "src-tauri/Cargo.toml") expect(read(f), f).not.toMatch(/^\s*(reqwest|hyper|ureq|isahc|surf|attohttpc|curl)\s*=/m);
  }
});

test("REQ-PLT-50 the updater plugin is declared only by the app crate", () => {
  const manifests = tracked("Cargo.toml", "crates", "src-tauri").filter((f) => f.endsWith("Cargo.toml"));
  const declaring = manifests.filter((f) => /^\s*tauri-plugin-updater\s*=/m.test(read(f)));
  expect(declaring).toEqual(["src-tauri/Cargo.toml"]);
});

test("REQ-NFR-100 REQ-NFR-110 the pinned pdfium build is not the V8 build", () => {
  expect(read("scripts/pdfium/fetch.sh")).toMatch(/pdfium-\$plat\.tgz/);
  expect(read("pdfium.lock")).not.toMatch(/v8/i);
});

test("REQ-NFR-160 the checksums job writes checksums and SBOMs and attests provenance", () => {
  const yml = read(".github/workflows/release.yml");
  expect(yml).toMatch(/sha256sum -- \* > SHA256SUMS\.txt/);
  expect(yml).toMatch(/scripts\/ci\/sbom\.sh/);
  expect(yml).toMatch(/actions\/attest-build-provenance@/);
});

const allowed = new Set(["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "Zlib", "MPL-2.0", "CC0-1.0", "Unlicense", "BlueOak-1.0.0", "Python-2.0", "GPL-3.0-only"]);
const ids = (expr) => expr.replace(/[()]/g, "").split(/\s+(?:AND|OR|WITH)\s+/);

test("REQ-NFR-200 every shipped npm package has an allowed license", () => {
  expect(existsSync("deny.toml")).toBe(true);
  const lock = JSON.parse(read("package-lock.json"));
  const shipped = Object.entries(lock.packages).filter(([name, p]) => name && !p.dev);
  expect(shipped.length).toBeGreaterThan(3);
  for (const [name, p] of shipped) {
    expect(p.license, name).toBeTruthy();
    expect(ids(p.license).some((id) => allowed.has(id)), `${name}: ${p.license}`).toBe(true);
  }
});

test("REQ-NFR-190 every Implemented MUST requirement is cited by a source or test file", () => {
  const sources = tracked("src", "crates", "src-tauri", "scripts").filter((f) => /\.(ts|tsx|rs|mjs|sh)$/.test(f)).map(read).join("\n");
  const missing = [];
  let musts = 0;
  for (const f of readdirSync("docs/requirements").filter((f) => f.endsWith(".md") && f !== "index.md")) {
    for (const block of read(`docs/requirements/${f}`).split(/^### /m).slice(1)) {
      const id = block.match(/^(REQ-[A-Z]+-\d+)/)?.[1];
      if (!id || !/\*\*Priority:\*\* MUST/.test(block) || !/\*\*Status:\*\* Implemented/.test(block)) continue;
      musts++;
      if (!new RegExp(`\\b${id}\\b`).test(sources)) missing.push(id);
    }
  }
  expect(musts).toBeGreaterThan(0);
  expect(missing).toEqual([]);
});
