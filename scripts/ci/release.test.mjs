import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { parse } from "yaml";
import { describe, expect, test } from "vitest";
import { PLATFORMS, configErrors, feedErrors } from "./check-updater.mjs";

const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const release = JSON.parse(readFileSync("src-tauri/tauri.release.conf.json", "utf8"));
const yml = readFileSync(".github/workflows/release.yml", "utf8");
const workflow = parse(yml);
const signature = Buffer.from("untrusted comment: signature from minisign\nRUQ...").toString("base64");
const feed = (version = "1.2.3") => ({
  version,
  platforms: Object.fromEntries(PLATFORMS.map((p) => [p, { url: `https://github.com/Gram21/annowltate/releases/download/v${version}/app`, signature }])),
});

test("REQ-PLT-40 bundle targets include DMG, NSIS, deb, rpm and AppImage", () => {
  expect(conf.bundle.active).toBe(true);
  expect(conf.bundle.targets).toBe("all");
});

test("REQ-PLT-40 bundle ships only the pinned pdfium resource, OCR components are downloaded", () => {
  expect(conf.bundle.resources).toEqual({ "../vendor/pdfium/current": "pdfium" });
  expect(readFileSync("scripts/tesseract/vendor.sh", "utf8")).toMatch(/tesseract-\$key\.tar\.gz/);
  expect(readFileSync("scripts/pdfium/fetch.sh", "utf8")).toMatch(/vendor\/pdfium\/current/);
});

test("REQ-OCR-120 release uploads each engine archive and pins its hash before the app build", () => {
  const upload = yml.indexOf("tesseract-*.tar.gz --clobber");
  const pin = yml.indexOf("scripts/ocr/make-manifest.mjs");
  const app = yml.indexOf("tauri-apps/tauri-action");
  expect(upload).toBeGreaterThan(0);
  expect(pin).toBeGreaterThan(upload);
  expect(app).toBeGreaterThan(pin);
});

test("REQ-PLT-40 build matrix covers macOS, Windows and Linux on x64 and arm64", () => {
  for (const os of ["macos-15", "windows-latest", "ubuntu-22.04", "ubuntu-22.04-arm"]) {
    expect(yml, os).toContain(`os: ${os}`);
  }
  expect(yml).toMatch(/scripts\/tesseract\/vendor\.sh/);
});

test("REQ-PLT-40 release job checks each required installer suffix", () => {
  const step = yml.slice(yml.indexOf("name: check-release"));
  for (const suffix of [".dmg", "-setup.exe", ".AppImage", ".deb", ".rpm"]) expect(step, suffix).toContain(suffix);
  expect(step).toMatch(/exit 1/);
});

test("REQ-PLT-50 the updater reads the release feed and holds a pubkey field", () => {
  expect(conf.plugins.updater.endpoints).toEqual(["https://github.com/Gram21/annowltate/releases/latest/download/latest.json"]);
  expect(typeof conf.plugins.updater.pubkey).toBe("string");
});

test("REQ-NFR-160 updater artifacts exist only in the release config", () => {
  expect(conf.bundle.createUpdaterArtifacts).toBeUndefined();
  expect(release.bundle.createUpdaterArtifacts).toBe(true);
  expect(yml).toContain("--config src-tauri/tauri.release.conf.json");
  expect(yml).toContain("TAURI_SIGNING_PRIVATE_KEY: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}");
  expect(yml).toContain("TAURI_SIGNING_PRIVATE_KEY_PASSWORD: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD }}");
});

test("REQ-NFR-160 release fails while the placeholder public key is in the config", () => {
  expect(yml).toContain("node scripts/ci/check-updater.mjs config src-tauri/tauri.conf.json");
  expect(configErrors(JSON.stringify({ plugins: { updater: { pubkey: "REPLACE_WITH_PUBLIC_KEY" } } }))).toHaveLength(1);
  expect(configErrors(JSON.stringify({ plugins: { updater: { pubkey: "dW50cnVzdGVkIGtleQ==" } } }))).toEqual([]);
});

test("REQ-NFR-160 the check-updater-json job rejects a latest.json without a signature per platform", () => {
  expect(yml).toMatch(/^  check-updater-json:/m);
  expect(yml).toContain("node scripts/ci/check-updater.mjs feed");
  expect(feedErrors(feed(), "1.2.3")).toEqual([]);
  const unsigned = feed();
  unsigned.platforms["linux-aarch64"].signature = "";
  expect(feedErrors(unsigned, "1.2.3")).toEqual(["linux-aarch64: no minisign signature"]);
  const notMinisign = feed();
  notMinisign.platforms["windows-x86_64"].signature = Buffer.from("plain text").toString("base64");
  expect(feedErrors(notMinisign, "1.2.3")).toEqual(["windows-x86_64: no minisign signature"]);
  const missing = feed();
  delete missing.platforms["darwin-aarch64"];
  expect(feedErrors(missing, "1.2.3")).toEqual(["darwin-aarch64: no entry"]);
  expect(feedErrors(feed("1.2.2"), "1.2.3")).toEqual(["latest.json version 1.2.2 is not 1.2.3"]);
});

test("REQ-PLT-40 release builds run in parallel and each one uploads an updater fragment", () => {
  const build = workflow.jobs.build;
  expect(build.strategy["fail-fast"]).toBe(false);
  expect(build.strategy).not.toHaveProperty("max-parallel");
  expect(build.strategy.matrix.include.map((entry) => entry.updater).sort()).toEqual([...PLATFORMS].sort());
  expect(yml).toContain("uploadUpdaterJson: 'false'");
  expect(build.steps.some((step) => step.uses?.startsWith("actions/upload-artifact@"))).toBe(true);
});

test("REQ-NFR-160 one merge job writes latest.json after every build and gates the checks", () => {
  expect(workflow.jobs["merge-updater-json"].needs.sort()).toEqual(["build", "release"]);
  expect(workflow.jobs["check-updater-json"].needs).toContain("merge-updater-json");
  expect(workflow.jobs.checksums.needs).toContain("merge-updater-json");
  expect(yml).toContain('gh release upload "$TAG" latest.json --clobber');
});

test("release waits for the CI run on the tagged commit and runs CI only when none appears", () => {
  const check = workflow.jobs.check;
  expect(check.permissions).toEqual({ actions: "read", contents: "read" });
  expect(check.outputs).toHaveProperty("passed");
  expect(check.steps.some((step) => step.uses?.startsWith("actions/checkout@") && step.with["sparse-checkout"] === "scripts/ci/wait-ci.sh")).toBe(true);
  expect(yml).toContain('bash scripts/ci/wait-ci.sh "$GITHUB_SHA"');
  expect(workflow.jobs.ci.needs).toBe("check");
  expect(workflow.jobs.ci.if).toBe("needs.check.outputs.passed != 'true'");
  expect(workflow.jobs.ci.uses).toBe("./.github/workflows/ci.yml");
});

describe("wait-ci.sh", () => {
  const run = (...runs) => runs;
  const done = (conclusion, id = 1) => ({ databaseId: id, status: "completed", conclusion });
  const busy = (status, id = 2) => ({ databaseId: id, status, conclusion: "" });
  const cancelled = (id = 3) => ({ databaseId: id, status: "completed", conclusion: "cancelled" });

  function waitCi(responses, env = {}) {
    const dir = mkdtempSync(join(tmpdir(), "wait-ci-"));
    writeFileSync(join(dir, "gh"), `#!/usr/bin/env bash\nn=$(cat "${dir}/count" 2>/dev/null || echo 0)\nn=$((n + 1))\necho $n > "${dir}/count"\nf="${dir}/$n.json"\n[ -f "$f" ] || f="${dir}/last.json"\ncat "$f"\n`);
    chmodSync(join(dir, "gh"), 0o755);
    responses.forEach((r, i) => writeFileSync(join(dir, `${i + 1}.json`), JSON.stringify(r)));
    writeFileSync(join(dir, "last.json"), JSON.stringify(responses.at(-1)));
    const out = join(dir, "github_output");
    writeFileSync(out, "");
    const result = spawnSync("bash", ["scripts/ci/wait-ci.sh", "abc123"], {
      encoding: "utf8",
      env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, WAIT_CI_GRACE: "0", WAIT_CI_INTERVAL: "0", WAIT_CI_TIMEOUT: "5", GITHUB_OUTPUT: out, ...env },
    });
    return { status: result.status, stderr: result.stderr, output: readFileSync(out, "utf8") };
  }

  test("passes when the newest run succeeded", () => {
    expect(waitCi([run(done("success"))])).toMatchObject({ status: 0, output: "passed=true\n" });
  });

  test("reports passed=false when no run appears after the grace period", () => {
    expect(waitCi([[]])).toMatchObject({ status: 0, output: "passed=false\n" });
  });

  test("fails when the newest run failed", () => {
    const result = waitCi([run(done("failure"))]);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("ended with conclusion 'failure'");
  });

  test("waits for a run that is still in progress", () => {
    expect(waitCi([run(busy("in_progress")), run(done("success"))])).toMatchObject({ status: 0, output: "passed=true\n" });
  });

  test("ignores cancelled runs and uses the newest other run", () => {
    expect(waitCi([[cancelled(), done("success", 1)]])).toMatchObject({ status: 0, output: "passed=true\n" });
    expect(waitCi([[cancelled(), done("failure", 1)]]).status).toBe(1);
  });

  test("fails when the wait times out", () => {
    const result = waitCi([run(busy("queued"))], { WAIT_CI_TIMEOUT: "0" });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("Timed out");
  });
});

test("release starts only after check passes and CI passed or was skipped for a passed run", () => {
  const { release, build } = workflow.jobs;
  expect(release.needs.sort()).toEqual(["check", "ci"]);
  expect(release.if).toContain("always()");
  expect(release.if).toContain("needs.check.result == 'success'");
  expect(release.if).toContain("needs.ci.result == 'success'");
  expect(release.if).toContain("needs.ci.result == 'skipped'");
  expect(build.needs).toBe("release");
  expect(build.environment).toBe("release");
});
