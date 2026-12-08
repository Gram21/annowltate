// Markdown summary of a dependency update for the weekly PR body.
// Usage: node scripts/ci/deps-summary.mjs <before dir> <after dir> [dropped file]
// Each dir holds package-lock.json, Cargo.lock, npm-audit.json and cargo-audit.json.
// Set DEPS_PAT_SET=true when the PR token can start CI.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export function npmVersions(lock) {
  const map = new Map();
  for (const [path, info] of Object.entries(lock.packages ?? {})) {
    if (!info.version || !path.includes("node_modules/")) continue;
    const name = path.slice(path.lastIndexOf("node_modules/") + "node_modules/".length);
    map.set(name, [...new Set([...(map.get(name) ?? []), info.version])].sort().join(", "));
  }
  return map;
}

export function cargoVersions(text) {
  const map = new Map();
  for (const block of text.split("[[package]]").slice(1)) {
    const name = /^name = "([^"]+)"/m.exec(block)?.[1];
    const version = /^version = "([^"]+)"/m.exec(block)?.[1];
    if (!name || !version) continue;
    map.set(name, [...new Set([...(map.get(name) ?? []), version])].sort().join(", "));
  }
  return map;
}

export function changes(before, after) {
  const names = [...new Set([...before.keys(), ...after.keys()])].sort();
  return names
    .filter((n) => before.get(n) !== after.get(n))
    .map((name) => ({ name, from: before.get(name) ?? "-", to: after.get(name) ?? "-" }));
}

export function npmAdvisories(audit) {
  const map = new Map();
  for (const [name, vuln] of Object.entries(audit.vulnerabilities ?? {})) {
    for (const via of vuln.via ?? []) {
      if (typeof via !== "object") continue;
      const id = via.url?.split("/").pop() ?? String(via.source);
      map.set(name, [...(map.get(name) ?? []), { id, title: via.title ?? "" }]);
    }
  }
  return map;
}

export function cargoAdvisories(audit) {
  const map = new Map();
  for (const v of audit.vulnerabilities?.list ?? []) {
    const name = v.package?.name ?? v.advisory?.package;
    map.set(name, [...(map.get(name) ?? []), { id: v.advisory.id, title: v.advisory.title ?? "" }]);
  }
  return map;
}

export function describe(change, beforeAdv, afterAdv) {
  const before = beforeAdv.get(change.name) ?? [];
  const after = afterAdv.get(change.name) ?? [];
  const fixed = before.filter((a) => !after.some((b) => b.id === a.id));
  const line = `\`${change.name}\` ${change.from} -> ${change.to}`;
  if (fixed.length) {
    return { security: true, text: `${line}: security fix ${fixed.map((a) => `${a.id} (${a.title})`).join(", ")}` };
  }
  return { security: false, text: `${line}: new version, no advisory` };
}

const readLock = (dir, f) => readFileSync(join(dir, f), "utf8");
const readJson = (dir, f) => {
  try {
    return JSON.parse(readFileSync(join(dir, f), "utf8"));
  } catch {
    return {};
  }
};
const count = (map) => [...map.values()].reduce((n, list) => n + list.length, 0);

export function summary({ beforeNpm, afterNpm, beforeCargo, afterCargo, beforeAudit, afterAudit, patSet, dropped = [] }) {
  const npmDiff = changes(npmVersions(beforeNpm), npmVersions(afterNpm)).map((c) => ({ ...c, eco: "npm" }));
  const cargoDiff = changes(cargoVersions(beforeCargo), cargoVersions(afterCargo)).map((c) => ({ ...c, eco: "cargo" }));
  const rows = [...npmDiff, ...cargoDiff].map((c) => ({
    eco: c.eco,
    ...describe(c, c.eco === "npm" ? beforeAudit.npm : beforeAudit.cargo, c.eco === "npm" ? afterAudit.npm : afterAudit.cargo),
  }));
  const lines = [
    "## Weekly dependency update",
    "",
    `Advisories before: npm ${count(beforeAudit.npm)}, cargo ${count(beforeAudit.cargo)}. After: npm ${count(afterAudit.npm)}, cargo ${count(afterAudit.cargo)}.`,
    "",
    "### Security fixes",
    ...(rows.some((r) => r.security) ? rows.filter((r) => r.security).map((r) => `- ${r.text}`) : ["- None."]),
    "",
    "### Other updates",
    ...(rows.some((r) => !r.security) ? rows.filter((r) => !r.security).map((r) => `- ${r.text}`) : ["- None."]),
  ];
  if (dropped.length) lines.push("", "### Dropped", ...dropped.map((d) => `- ${d}`));
  if (!patSet) {
    lines.push(
      "",
      "### CI",
      "",
      "This PR uses the default token. GitHub does not start workflows for it.",
      "CI does not run on this PR. Set the repository secret `DEPS_PR_TOKEN` to start CI.",
    );
  }
  return lines.join("\n") + "\n";
}

function main([beforeDir, afterDir, droppedFile]) {
  if (!beforeDir || !afterDir) {
    console.error("usage: deps-summary.mjs <before dir> <after dir> [dropped file]");
    process.exit(2);
  }
  const dropped = droppedFile ? readFileSync(droppedFile, "utf8").split("\n").filter(Boolean) : [];
  const load = (dir) => ({
    npm: readJson(dir, "npm-audit.json"),
    cargo: readJson(dir, "cargo-audit.json"),
  });
  const b = load(beforeDir);
  const a = load(afterDir);
  process.stdout.write(
    summary({
      beforeNpm: JSON.parse(readLock(beforeDir, "package-lock.json")),
      afterNpm: JSON.parse(readLock(afterDir, "package-lock.json")),
      beforeCargo: readLock(beforeDir, "Cargo.lock"),
      afterCargo: readLock(afterDir, "Cargo.lock"),
      beforeAudit: { npm: npmAdvisories(b.npm), cargo: cargoAdvisories(b.cargo) },
      afterAudit: { npm: npmAdvisories(a.npm), cargo: cargoAdvisories(a.cargo) },
      patSet: process.env.DEPS_PAT_SET === "true",
      dropped,
    }),
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main(process.argv.slice(2));
