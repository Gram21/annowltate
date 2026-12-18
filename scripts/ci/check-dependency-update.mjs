// Refuses a dependency update artifact that changes more than versions.
// The artifact comes from a job that ran package code, so every file is parsed and checked here.
// Usage: node scripts/ci/check-dependency-update.mjs <artifact dir>   (compares with HEAD)
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { pathToFileURL } from "node:url";

const REGISTRY = "https://registry.npmjs.org/";
const COMPARATOR = String.raw`[~^<>=]*\s*v?(?:\d+|[xX*])(?:\.(?:\d+|[xX*])){0,2}(?:-[\w.-]+)?(?:\+[\w.-]+)?`;
const RANGE = new RegExp(`^\\s*${COMPARATOR}(?:(?:\\s*\\|\\|\\s*|\\s+(?:-\\s+)?)${COMPARATOR})*\\s*$`);
const GROUPS = ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"];
const VERSION_LITERAL = /"[~^<>=]*\s*\d+(?:\.\d+){0,2}(?:-[\w.-]+)?(?:\+[\w.-]+)?"/g;

export const allowedFile = (path) =>
  ["package.json", "package-lock.json", "Cargo.lock", "Cargo.toml", "pr-body.md", "src-tauri/Cargo.toml"].includes(path) ||
  /^crates\/[^/]+\/Cargo\.toml$/.test(path);

export function checkPackageJson(before, after) {
  const errors = [];
  const a = JSON.parse(before);
  const b = JSON.parse(after);
  for (const group of GROUPS) {
    const names = (pkg) => Object.keys(pkg[group] ?? {}).join();
    if (names(a) !== names(b)) errors.push(`package.json: ${group} lists different packages`);
    for (const [name, range] of Object.entries(b[group] ?? {})) {
      if (typeof range !== "string" || !RANGE.test(range)) errors.push(`package.json: ${name} has a non-semver spec ${JSON.stringify(range)}`);
    }
    a[group] = b[group] = null;
  }
  if (JSON.stringify(a) !== JSON.stringify(b)) errors.push("package.json changed beyond versions");
  return errors;
}

export function checkPackageLock(text) {
  const errors = [];
  const lock = JSON.parse(text);
  for (const [path, entry] of Object.entries(lock.packages ?? {})) {
    if (path === "") continue;
    if (entry.link || entry.inBundle) {
      errors.push(`package-lock.json: ${path} is linked or bundled`);
      continue;
    }
    if (typeof entry.resolved !== "string" || !entry.resolved.startsWith(REGISTRY)) {
      errors.push(`package-lock.json: ${path} is not resolved from the npm registry`);
      continue;
    }
    const name = entry.name ?? path.split("node_modules/").at(-1);
    if (!entry.resolved.slice(REGISTRY.length).startsWith(`${name}/-/`)) errors.push(`package-lock.json: ${path} resolves to a different package than ${name}`);
    for (const group of ["dependencies", "optionalDependencies", "peerDependencies"]) {
      for (const [dependency, range] of Object.entries(entry[group] ?? {})) {
        if (typeof range !== "string" || !RANGE.test(range)) errors.push(`package-lock.json: ${path} depends on ${dependency} by ${JSON.stringify(range)}`);
      }
    }
    if (typeof entry.integrity !== "string" || !entry.integrity.startsWith("sha512-")) errors.push(`package-lock.json: ${path} has no sha512 integrity hash`);
  }
  for (const key of Object.keys(lock)) {
    if (!["name", "version", "lockfileVersion", "requires", "packages"].includes(key)) errors.push(`package-lock.json: unexpected top-level field ${key}`);
  }
  return errors;
}

export function checkCargoToml(path, before, after) {
  const a = before.split("\n");
  const b = after.split("\n");
  if (a.length !== b.length) return [`${path}: line count changed`];
  const norm = (line) => line.replace(VERSION_LITERAL, '"V"');
  return a.flatMap((line, i) => (norm(line) === norm(b[i]) ? [] : [`${path}:${i + 1} changed beyond a version`]));
}

const sources = (lock) => [...lock.matchAll(/^source = "([^"]+)"/gm)].map((m) => m[1]);

export function checkCargoLock(before, after) {
  const known = new Set(sources(before));
  const errors = [...new Set(sources(after).filter((s) => !known.has(s)))].map((s) => `Cargo.lock: new source ${s}`);
  for (const block of after.split("[[package]]").slice(1)) {
    if (/^source = "registry\+/m.test(block) && !/^checksum = "[0-9a-f]{64}"/m.test(block)) {
      errors.push(`Cargo.lock: ${/^name = "([^"]+)"/m.exec(block)?.[1]} has no checksum`);
    }
  }
  return errors;
}

const walk = (dir) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile())
    .map((e) => relative(dir, join(e.parentPath, e.name)));

export function check(dir, head = (path) => execFileSync("git", ["show", `HEAD:${path}`], { encoding: "utf8" })) {
  const files = walk(dir);
  const errors = files.filter((f) => !allowedFile(f)).map((f) => `unexpected file ${f}`);
  for (const f of files.filter(allowedFile)) {
    const after = readFileSync(join(dir, f), "utf8");
    if (f === "package.json") errors.push(...checkPackageJson(head(f), after));
    else if (f === "package-lock.json") errors.push(...checkPackageLock(after));
    else if (f === "Cargo.lock") errors.push(...checkCargoLock(head(f), after));
    else if (f.endsWith("Cargo.toml")) errors.push(...checkCargoToml(f, head(f), after));
  }
  return errors;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const errors = check(process.argv[2] ?? (console.error("usage: check-dependency-update.mjs <artifact dir>"), process.exit(2)));
  for (const e of errors) console.error(`::error::${e}`);
  if (errors.length > 0) process.exit(1);
  console.log("Dependency update changes versions only.");
}
