import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { expect, test } from "vitest";
import { derive, render, scanImports, splice } from "./c4.mjs";

const model = {
  system: { name: "s", description: "d" }, people: [{ id: "user", name: "U" }], external: [], containers: [{ id: "core", name: "C", tech: "t" }],
  components: { core: [{ id: "app", source: "crate:a" }, { id: "domain", source: "crate:d" }, { id: "pdf", source: "crate:p" }] },
  allowed: [["app", "*"], ["pdf", "domain"]], relations: [],
};
const crate = (name, deps = [], externalDeps = []) => ({ name, deps, externalDeps });
const none = { folders: [], edges: [] };

test("clean graph passes", () => {
  expect(derive(model, [crate("a", ["p"]), crate("d"), crate("p", ["d"])], none).errors).toEqual([]);
});
test("REQ-NFR-170 forbidden edge", () => {
  expect(derive(model, [crate("a"), crate("d", ["p"]), crate("p")], none).errors[0]).toMatch(/edge: domain -> pdf/);
});
test("REQ-NFR-170 uncovered crate and ghost component", () => {
  const e = derive(model, [crate("a"), crate("d"), crate("x")], none).errors.join();
  expect(e).toMatch(/coverage: crate x/);
  expect(e).toMatch(/ghost: component pdf/);
});
test("tauri import outside platform", () => {
  expect(derive(model, [crate("a"), crate("d"), crate("p")], { folders: [], edges: [], tauri: ["src/ui"] }).errors.join()).toMatch(/tauri: src\/ui/);
});
test("domain purity", () => {
  expect(derive(model, [crate("annowltate-domain", [], ["tokio"])], none).errors.join()).toMatch(/domain purity/);
});
test("REQ-NFR-170 tauri dependency only in the app crate", () => {
  const e = derive(model, [crate("a", [], ["tauri"]), crate("d"), crate("p", [], ["tauri-plugin-dialog"])], none).errors;
  expect(e).toEqual(["tauri: crate p depends on tauri-plugin-dialog"]);
});
test("render is stable and splice keeps outside text", () => {
  const body = render(model, [["app", "pdf"]]);
  expect(render(model, [["app", "pdf"]])).toBe(body);
  const doc = splice("head\n", body);
  expect(splice(doc, body)).toBe(doc);
});
test("REQ-NFR-180 a changed edge set changes the rendered diagram", () => {
  const doc = splice("head\n", render(model, [["app", "pdf"]]));
  expect(splice(doc, render(model, [["app", "pdf"], ["pdf", "domain"]]))).not.toBe(doc);
});
test("REQ-NFR-170 frontend layer imports in nested files and dynamic imports are seen", () => {
  const root = mkdtempSync(join(tmpdir(), "c4-"));
  const put = (rel, text) => {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), text);
  };
  put("src/ui/nested/A.tsx", 'import { x } from "../../platform/ipc";\n');
  put("src/ui/B.tsx", 'export const load = () => import("../platform/ipc");\n');
  put("src/ui/C.tsx", 'export const t = () => import("@tauri-apps/api/core");\n');
  put("src/ui/D.test.tsx", 'import { x } from "../platform/ipc";\n');
  put("src/platform/ipc.ts", "export const x = 1;\n");
  const layers = { ...model, components: { webview: [{ id: "ui", source: "src/ui" }, { id: "platform", source: "src/platform" }] }, allowed: [] };
  const e = derive(layers, [], scanImports(root)).errors.join();
  expect(e).toMatch(/edge: ui -> platform not allowed/);
  expect(e).toMatch(/tauri: src\/ui/);
});
