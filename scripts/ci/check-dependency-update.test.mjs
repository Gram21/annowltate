import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { expect, test } from "vitest";
import { allowedFile, check, checkCargoLock, checkCargoToml, checkPackageJson, checkPackageLock } from "./check-dependency-update.mjs";

const pkg = (deps, extra = {}) => JSON.stringify({ name: "x", scripts: { build: "vite build" }, dependencies: deps, ...extra });
const entry = (name, over = {}) => ({ resolved: `https://registry.npmjs.org/${name}/-/${name}-1.0.0.tgz`, integrity: "sha512-abc", ...over });
const lock = (packages) => JSON.stringify({ lockfileVersion: 3, packages: { "": {}, ...packages } });
const crate = (name, extra = "") => `[[package]]\nname = "${name}"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "${"a".repeat(64)}"\n${extra}`;

test("a version bump in package.json passes", () => {
  expect(checkPackageJson(pkg({ zod: "^3.0.0" }), pkg({ zod: "^4.1.0" }))).toEqual([]);
});

test("package.json refuses a new script, a new package and a git spec", () => {
  expect(checkPackageJson(pkg({ zod: "^3.0.0" }), pkg({ zod: "^3.0.0" }, { scripts: { build: "curl x" } }))).toEqual(["package.json changed beyond versions"]);
  expect(checkPackageJson(pkg({ zod: "^3.0.0" }), pkg({ zod: "^3.0.0", evil: "^1.0.0" }))[0]).toMatch(/different packages/);
  expect(checkPackageJson(pkg({ zod: "^3.0.0" }), pkg({ zod: "github:evil/zod" }))[0]).toMatch(/non-semver/);
});

test("package-lock refuses other hosts, mismatched tarballs and missing hashes", () => {
  expect(checkPackageLock(lock({ "node_modules/zod": entry("zod") }))).toEqual([]);
  expect(checkPackageLock(lock({ "node_modules/zod": entry("zod", { resolved: "https://evil.example/zod.tgz" }) }))[0]).toMatch(/not resolved/);
  expect(checkPackageLock(lock({ "node_modules/zod": entry("zod", { resolved: "https://registry.npmjs.org/other/-/other-1.0.0.tgz" }) }))[0]).toMatch(/different package/);
  expect(checkPackageLock(lock({ "node_modules/zod": entry("zod", { integrity: "sha1-abc" }) }))[0]).toMatch(/sha512/);
});

test("Cargo.toml allows version literals to change and nothing else", () => {
  const before = 'serde = "1.0.1"\nreqwest = { version = "0.12", features = ["blocking"] }\n';
  expect(checkCargoToml("Cargo.toml", before, 'serde = "1.2.0"\nreqwest = { version = "0.13", features = ["blocking"] }\n')).toEqual([]);
  expect(checkCargoToml("Cargo.toml", before, 'serde = "1.0.1"\nreqwest = { git = "https://evil", features = ["blocking"] }\n')).toHaveLength(1);
  expect(checkCargoToml("Cargo.toml", before, 'serde = "1.0.1"\n')).toEqual(["Cargo.toml: line count changed"]);
});

test("Cargo.lock refuses a new source and a registry package without checksum", () => {
  expect(checkCargoLock(crate("a"), crate("a") + crate("b"))).toEqual([]);
  expect(checkCargoLock(crate("a"), `${crate("a")}[[package]]\nname = "b"\nversion = "1.0.0"\nsource = "git+https://evil"\n`)[0]).toMatch(/new source/);
  expect(checkCargoLock(crate("a"), `${crate("a")}[[package]]\nname = "b"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n`)[0]).toMatch(/no checksum/);
});

test("the file set is limited to manifests, lock files and the PR body", () => {
  expect(["package.json", "crates/pdf/Cargo.toml", "src-tauri/Cargo.toml", "pr-body.md"].every(allowedFile)).toBe(true);
  expect(["scripts/ci/deps.sh", ".github/workflows/ci.yml", "crates/pdf/build.rs"].some(allowedFile)).toBe(false);
});

test("check reports an unexpected file in the artifact directory", () => {
  const dir = mkdtempSync(join(tmpdir(), "dep-check-"));
  for (const [name, text] of [["package.json", pkg({ zod: "^4.0.0" })], ["scripts/evil.sh", "x"]]) {
    mkdirSync(dirname(join(dir, name)), { recursive: true });
    writeFileSync(join(dir, name), text);
  }
  expect(check(dir, () => pkg({ zod: "^3.0.0" }))).toEqual(["unexpected file scripts/evil.sh"]);
});
