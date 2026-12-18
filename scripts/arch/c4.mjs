// Generates docs/architecture/c4.md from architecture/model.yaml, cargo metadata and src/ imports.
// Usage: node scripts/arch/c4.mjs [--check]
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { parse } from "yaml";

const BEGIN = "<!-- c4:begin -->";
const END = "<!-- c4:end -->";
const DOMAIN_ALLOWED = new Set(["serde", "thiserror"]);

export function derive(model, crates, imports) {
  const comps = Object.values(model.components).flat();
  const bySource = new Map(comps.map((c) => [c.source, c.id]));
  const errors = [];
  const edges = new Set();

  for (const c of crates) if (!bySource.has(`crate:${c.name}`)) errors.push(`coverage: crate ${c.name} has no component`);
  for (const f of imports.folders) if (!bySource.has(`src/${f}`)) errors.push(`coverage: src/${f} has no component`);
  for (const c of comps) {
    const ok = c.source.startsWith("crate:") ? crates.some((k) => `crate:${k.name}` === c.source) : imports.folders.includes(c.source.slice(4));
    if (!ok) errors.push(`ghost: component ${c.id} source ${c.source} not found`);
  }
  for (const c of crates)
    for (const d of c.deps) {
      const from = bySource.get(`crate:${c.name}`), to = bySource.get(`crate:${d}`);
      if (from && to) edges.add(`${from}|${to}`);
    }
  for (const [f, t] of imports.edges) {
    const from = bySource.get(`src/${f}`), to = bySource.get(`src/${t}`);
    if (from && to && from !== to) edges.add(`${from}|${to}`);
  }
  for (const f of imports.tauri ?? []) errors.push(`tauri: ${f} imports @tauri-apps outside src/platform`);
  for (const e of edges) {
    const [a, b] = e.split("|");
    if (!model.allowed.some(([x, y]) => x === a && (y === "*" || y === b))) errors.push(`edge: ${a} -> ${b} not allowed`);
  }
  const domain = crates.find((c) => c.name === "annowltate-domain");
  for (const d of domain?.externalDeps ?? []) if (!DOMAIN_ALLOWED.has(d)) errors.push(`domain purity: annowltate-domain depends on ${d}`);
  for (const c of crates)
    if (bySource.get(`crate:${c.name}`) !== "app")
      for (const d of c.externalDeps) if (d.startsWith("tauri")) errors.push(`tauri: crate ${c.name} depends on ${d}`);
  return { edges: [...edges].sort().map((e) => e.split("|")), errors };
}

export function render(model, edges) {
  const q = (s) => `"${s.replace(/"/g, "'")}"`;
  const out = [];
  out.push("```mermaid", "flowchart LR");
  out.push(`  subgraph ctx[${q(model.system.name + " (system context)")}]`, `    sys[${q(model.system.name + ": " + model.system.description)}]`, "  end");
  for (const p of model.people) out.push(`  ${p.id}([${q(p.name)}])`);
  for (const e of model.external) out.push(`  ${e.id}[${q(e.name)}]`);
  out.push("  user --> sys");
  for (const [a, b] of model.relations) {
    if (model.people.some((p) => p.id === a) || model.external.some((x) => x.id === a) || model.external.some((x) => x.id === b)) {
      if (!["user", "latex"].includes(a) || a === "latex") out.push(`  ${a === "app" || a === "watch" ? "sys" : a} -->|${q(model.relations.find((r) => r[0] === a && r[1] === b)[2])}| ${b}`);
    }
  }
  out.push("```", "", "```mermaid", "flowchart LR");
  for (const c of model.containers) {
    out.push(`  subgraph ${c.id}[${q(c.name + " (" + c.tech + ")")}]`);
    for (const k of model.components[c.id] ?? []) out.push(`    ${k.id}[${q(k.id)}]`);
    out.push("  end");
  }
  for (const [a, b] of [...edges].sort()) out.push(`  ${a} --> ${b}`);
  for (const [a, b, l] of model.relations) {
    const comp = (id) => Object.values(model.components).flat().some((c) => c.id === id);
    if (comp(a) && comp(b)) out.push(`  ${a} -. ${q(l)} .-> ${b}`);
  }
  out.push("```");
  return out.join("\n");
}

function walk(dir) {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });
}

export function scanImports(root) {
  const src = join(root, "src");
  const folders = readdirSync(src).filter((n) => statSync(join(src, n)).isDirectory() && n !== "locales");
  const edges = [], tauri = [];
  for (const f of folders)
    for (const file of walk(join(src, f)).filter((p) => /\.tsx?$/.test(p) && !/\.test\./.test(p))) {
      const text = readFileSync(file, "utf8");
      for (const m of text.matchAll(/(?:from\s+|import\(\s*)["'](\.{1,2}\/[^"']*)["']/g))
        edges.push([f, relative(src, resolve(dirname(file), m[1])).split(sep)[0]]);
      if (f !== "platform" && /(?:from\s+|import\(\s*)["']@tauri-apps\//.test(text)) tauri.push(`src/${f}`);
    }
  return { folders, edges, tauri };
}

export function loadCrates(root) {
  const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 }));
  const members = new Set(meta.workspace_members);
  const pkgs = meta.packages.filter((p) => members.has(p.id));
  const names = new Set(pkgs.map((p) => p.name));
  return pkgs.map((p) => ({
    name: p.name,
    deps: p.dependencies.filter((d) => d.kind !== "dev" && names.has(d.name)).map((d) => d.name),
    externalDeps: p.dependencies.filter((d) => d.kind !== "dev" && !names.has(d.name)).map((d) => d.name),
  }));
}

export function splice(doc, body) {
  const block = `${BEGIN}\n${body}\n${END}`;
  if (!doc.includes(BEGIN)) return `# Architecture diagrams\n\nGenerated by \`make arch\`. Do not edit between the markers.\n\n${block}\n`;
  return doc.replace(new RegExp(`${BEGIN}[\\s\\S]*${END}`), () => block);
}

if (process.argv[1] && resolve(process.argv[1]) === new URL(import.meta.url).pathname) {
  const root = resolve(new URL("../..", import.meta.url).pathname);
  const model = parse(readFileSync(join(root, "architecture/model.yaml"), "utf8"));
  const { edges, errors } = derive(model, loadCrates(root), scanImports(root));
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exit(1);
  }
  if (process.argv.includes("--check")) process.exit(0);
  const file = join(root, "docs/architecture/c4.md");
  writeFileSync(file, splice(existsSync(file) ? readFileSync(file, "utf8") : "", render(model, edges)));
}
