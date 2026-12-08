import { expect, test } from "vitest";
import { cargoAdvisories, cargoVersions, npmAdvisories, npmVersions, summary } from "./deps-summary.mjs";

const npmLock = (versions) => ({
  packages: Object.fromEntries(Object.entries(versions).map(([n, v]) => [`node_modules/${n}`, { version: v }])),
});
const cargoLock = (pkgs) => pkgs.map(([n, v]) => `[[package]]\nname = "${n}"\nversion = "${v}"\n`).join("\n");
const npmAudit = (name, ghsa, title) => ({
  vulnerabilities: { [name]: { via: [{ url: `https://github.com/advisories/${ghsa}`, title }] } },
});

test("deps-summary maps npm and cargo lock versions", () => {
  expect(npmVersions(npmLock({ zod: "4.6.7" })).get("zod")).toBe("4.6.7");
  expect(cargoVersions(cargoLock([["serde", "1.0.2"]])).get("serde")).toBe("1.0.2");
});

test("deps-summary labels an update that clears an advisory as a security fix", () => {
  const out = summary({
    beforeNpm: npmLock({ "left-pad": "1.0.0", zod: "4.6.7" }),
    afterNpm: npmLock({ "left-pad": "1.0.1", zod: "4.6.8" }),
    beforeCargo: cargoLock([["serde", "1.0.2"]]),
    afterCargo: cargoLock([["serde", "1.0.2"]]),
    beforeAudit: { npm: npmAdvisories(npmAudit("left-pad", "GHSA-aaaa-bbbb-cccc", "Bad pad")), cargo: new Map() },
    afterAudit: { npm: new Map(), cargo: new Map() },
    patSet: true,
  });
  expect(out).toContain("`left-pad` 1.0.0 -> 1.0.1: security fix GHSA-aaaa-bbbb-cccc (Bad pad)");
  expect(out).toContain("`zod` 4.6.7 -> 4.6.8: new version, no advisory");
  expect(out).not.toContain("### CI");
});

test("deps-summary notes the default token limit when no PAT is set", () => {
  const empty = { npm: new Map(), cargo: new Map() };
  const out = summary({
    beforeNpm: npmLock({}),
    afterNpm: npmLock({}),
    beforeCargo: "",
    afterCargo: cargoLock([["anyhow", "1.0.100"]]),
    beforeAudit: empty,
    afterAudit: empty,
    patSet: false,
  });
  expect(out).toContain("`anyhow` - -> 1.0.100: new version, no advisory");
  expect(out).toContain("DEPS_PR_TOKEN");
});

test("deps-summary reads cargo advisories from cargo audit JSON", () => {
  const map = cargoAdvisories({
    vulnerabilities: { list: [{ advisory: { id: "RUSTSEC-2024-0001", title: "Flaw" }, package: { name: "time" } }] },
  });
  expect(map.get("time")).toEqual([{ id: "RUSTSEC-2024-0001", title: "Flaw" }]);
});
