import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { bundled, cargoNotices, generated, npmNotices, outFile } from "./generate.mjs";

const pkg = (id, name, license, extra = {}) => ({ id, name, version: "1.0.0", license, ...extra });
const node = (id, deps) => ({ id, deps });

test("REQ-PLT-130 cargo notices keep normal and build dependencies and drop dev-only ones", () => {
  const meta = {
    workspace_members: ["app 0.1.0"],
    packages: [pkg("app 0.1.0", "app", "GPL-3.0-only"), pkg("a 1.0.0", "a", "MIT"), pkg("b 1.0.0", "b", "ISC"), pkg("t 1.0.0", "t", "MIT")],
    resolve: {
      nodes: [
        node("app 0.1.0", [
          { pkg: "a 1.0.0", dep_kinds: [{ kind: null }] },
          { pkg: "t 1.0.0", dep_kinds: [{ kind: "dev" }] },
        ]),
        node("a 1.0.0", [{ pkg: "b 1.0.0", dep_kinds: [{ kind: "build" }] }]),
        node("b 1.0.0", []),
        node("t 1.0.0", []),
      ],
    },
  };
  expect(cargoNotices(meta)).toEqual([
    { name: "a", version: "1.0.0", license: "MIT" },
    { name: "b", version: "1.0.0", license: "ISC" },
  ]);
});

test("REQ-PLT-130 npm notices skip the root and dev packages and read licence objects", () => {
  const lock = {
    packages: {
      "": { name: "app", version: "0.0.1" },
      "node_modules/react": { version: "19.0.0", license: "MIT" },
      "node_modules/@scope/pkg": { version: "2.0.0", license: { type: "Apache-2.0" } },
      "node_modules/vite": { version: "7.0.0", license: "MIT", dev: true },
    },
  };
  expect(npmNotices(lock)).toEqual([
    { name: "@scope/pkg", version: "2.0.0", license: "Apache-2.0" },
    { name: "react", version: "19.0.0", license: "MIT" },
  ]);
});

test("REQ-NFR-200 a package without a licence id fails the generator", () => {
  expect(() => npmNotices({ packages: { "node_modules/x": { version: "1.0.0" } } })).toThrow(/no licence in metadata: x/);
});

test("REQ-NFR-200 every bundled native component has a licence id, source URL and licence text", () => {
  const entries = JSON.parse(generated()).bundled;
  expect(entries.map((n) => n.name)).toEqual(bundled.map((n) => n.name));
  for (const n of entries) {
    expect(n.license, n.name).toBeTruthy();
    expect(n.source, n.name).toMatch(/^https:\/\//);
    expect(n.licenseText.trim().length, n.name).toBeGreaterThan(0);
  }
}, 60000);

test("REQ-PLT-130 committed third-party notices match Cargo.lock and package-lock.json", () => {
  expect(readFileSync(outFile, "utf8"), "run: node scripts/notices/generate.mjs").toBe(generated());
});
