import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { pathToFileURL } from "node:url";

const LIMIT = 20;
const isTest = (f) => /\.test\.[cm]?[jt]sx?$/.test(f) || /(^|\/)tests?\//.test(f) || /_test\.rs$/.test(f);
const ids = (text) => new Set(text.match(/REQ-[A-Z]+-\d+/g) ?? []);

export function traceRequirements() {
  const tracked = execFileSync("git", ["ls-files", "src", "crates", "src-tauri", "scripts"], { encoding: "utf8" }).split("\n").filter((f) => /\.(ts|tsx|js|mjs|rs|sh)$/.test(f));
  const impl = new Set();
  const test = new Set();
  for (const f of tracked) {
    const text = readFileSync(f, "utf8");
    if (isTest(f)) for (const id of ids(text)) test.add(id);
    else if (f.endsWith(".rs") && text.includes("#[cfg(test)]")) {
      const cut = text.indexOf("#[cfg(test)]");
      for (const id of ids(text.slice(0, cut))) impl.add(id);
      for (const id of ids(text.slice(cut))) test.add(id);
    } else for (const id of ids(text)) impl.add(id);
  }

  const implemented = [];
  for (const f of readdirSync("docs/requirements").filter((f) => f.endsWith(".md") && f !== "index.md")) {
    for (const block of readFileSync(`docs/requirements/${f}`, "utf8").split(/^### /m).slice(1)) {
      const id = block.match(/^(REQ-[A-Z]+-\d+)/)?.[1];
      if (!id || !/\*\*Status:\*\* Implemented/.test(block)) continue;
      implemented.push({ id, must: /\*\*Priority:\*\* MUST/.test(block) });
    }
  }
  return {
    implemented,
    impl,
    test,
    lackImpl: implemented.filter((r) => !impl.has(r.id)).map((r) => r.id),
    lackTest: implemented.filter((r) => !test.has(r.id)).map((r) => r.id),
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { implemented, lackImpl, lackTest } = traceRequirements();
  const lackBoth = implemented.filter((r) => lackImpl.includes(r.id) && lackTest.includes(r.id)).map((r) => r.id);
  const musts = implemented.filter((r) => r.must);
  const report = (label, list) => `${label}: ${list.length}\n  ${list.slice(0, LIMIT).join(" ")}${list.length > LIMIT ? " ..." : ""}`;
  console.log(`Implemented requirements: ${implemented.length} (MUST: ${musts.length})`);
  console.log(`MUST lacking impl citation: ${musts.filter((r) => lackImpl.includes(r.id)).length}, lacking test citation: ${musts.filter((r) => lackTest.includes(r.id)).length}`);
  console.log(report("Lacking impl citation (source file)", lackImpl));
  console.log(report("Lacking test citation (test file)", lackTest));
  console.log(report("Lacking both", lackBoth));
}
