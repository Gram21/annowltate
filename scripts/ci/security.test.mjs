import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const caps = JSON.parse(readFileSync("src-tauri/capabilities/default.json", "utf8"));
const csp = Object.fromEntries(
  conf.app.security.csp.split(";").map((d) => d.trim().split(/\s+/)).map(([k, ...v]) => [k, v]),
);

test("REQ-NFR-130 CSP blocks inline scripts, eval and remote origins", () => {
  expect(csp["script-src"]).toEqual(["'self'"]);
  expect(csp["default-src"]).toEqual(["'self'"]);
  for (const [name, values] of Object.entries(csp)) {
    expect(values, name).not.toContain("'unsafe-eval'");
    expect(values, name).not.toContain("*");
    expect(values.filter((v) => /^https?:\/\/(?!(owl|ipc)\.localhost)/.test(v)), name).toEqual([]);
  }
  expect(csp["object-src"]).toEqual(["'none'"]);
  expect(csp["frame-src"]).toEqual(["'none'"]);
});

test("REQ-NFR-130 CSP sources are limited to keywords and local schemes, styles allow inline", () => {
  const local = ["'self'", "'none'", "blob:", "data:", "ipc:", "owl:", "http://ipc.localhost", "http://owl.localhost"];
  for (const [name, values] of Object.entries(csp)) {
    for (const v of values) expect(local.concat("'unsafe-inline'"), `${name} ${v}`).toContain(v);
    expect(values.includes("'unsafe-inline'"), name).toBe(name === "style-src");
  }
  expect(csp["style-src"]).toEqual(["'self'", "'unsafe-inline'"]);
});

test("REQ-NFR-140 only local schemes may connect", () => {
  expect(csp["connect-src"].sort()).toEqual(["http://ipc.localhost", "http://owl.localhost", "ipc:", "owl:"]);
});

test("REQ-NFR-120 main window capability grants no fs, shell, opener or http", () => {
  const updates = ["updater:default", "process:allow-restart"];
  for (const p of caps.permissions) expect(p.startsWith("core:") || updates.includes(p), p).toBe(true);
  expect(caps.permissions.join()).not.toMatch(/fs|shell|opener|http/);
});

test("REQ-NFR-150 no telemetry dependency in the web app", () => {
  const pkg = JSON.parse(readFileSync("package.json", "utf8"));
  const deps = Object.keys({ ...pkg.dependencies, ...pkg.devDependencies }).join();
  expect(deps).not.toMatch(/sentry|analytics|telemetry|posthog|mixpanel/i);
});

test("REQ-NFR-130 frontend models load with a frozen Object.prototype", async () => {
  expect(conf.app.security.freezePrototype).toBe(true);
  const { execFileSync } = await import("node:child_process");
  const code = `Object.freeze(Object.prototype); const z = (await import("zod")).z; z.object({a: z.string()}).parse({a: "x"});`;
  expect(() => execFileSync("node", ["--input-type=module", "-e", code], { stdio: "pipe" })).not.toThrow();
});
