import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { afterEach, beforeEach, describe, expect, test } from "vitest";

let dir;
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "mac-install-"));
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

const cask = (version, line) => {
  const sums = join(dir, "SHA256SUMS.txt");
  writeFileSync(sums, `${line}\n`);
  return spawnSync("sh", ["scripts/ci/homebrew-cask.sh", version, sums], { encoding: "utf8" });
};
const hash = "a".repeat(64);

test("REQ-PLT-45 cask holds the version and the checksum of the dmg", () => {
  const { stdout } = cask("2.3.4", `${hash}  annowltate_2.3.4_aarch64.dmg`);
  expect(stdout).toContain('version "2.3.4"');
  expect(stdout).toContain(`sha256 "${hash}"`);
  expect(stdout).toContain('"com.apple.quarantine", "{{appdir}}/annowltate.app"');
});

test("REQ-PLT-45 cask generator fails on a missing dmg or an unsafe version", () => {
  expect(cask("2.3.4", `${hash}  other.dmg`).stderr).toContain("is not listed");
  expect(cask('2.3.4"#{x}', `${hash}  annowltate_2.3.4_aarch64.dmg`).stderr).toContain("invalid version");
});

// Builds a small dmg with a fake app, so it needs hdiutil on Apple silicon.
describe.runIf(process.platform === "darwin" && process.arch === "arm64")("install script", { timeout: 60_000 }, () => {
  const install = (checksum) => {
    const src = join(dir, "src");
    mkdirSync(join(src, "annowltate.app", "Contents"), { recursive: true });
    writeFileSync(join(src, "annowltate.app", "Contents", "Info.plist"), "fake");
    const release = join(dir, "release");
    mkdirSync(release);
    const dmg = "annowltate_9.8.7_aarch64.dmg";
    execFileSync("hdiutil", ["create", "-quiet", "-fs", "HFS+", "-srcfolder", src, join(release, dmg)]);
    const sha = checksum ?? createHash("sha256").update(readFileSync(join(release, dmg))).digest("hex");
    writeFileSync(join(release, "SHA256SUMS.txt"), `${sha}  ${dmg}\n`);
    return spawnSync("sh", ["scripts/install-macos.sh"], {
      encoding: "utf8",
      env: {
        ...process.env,
        ANNOWLTATE_VERSION: "9.8.7",
        ANNOWLTATE_INSTALL_DIR: join(dir, "Applications"),
        ANNOWLTATE_DOWNLOAD_URL: pathToFileURL(release).href,
      },
    });
  };
  const installed = () => join(dir, "Applications", "annowltate.app", "Contents", "Info.plist");

  test("REQ-PLT-42 installs the app from the dmg", () => {
    expect(install().status).toBe(0);
    expect(existsSync(installed())).toBe(true);
  });

  test("REQ-PLT-42 refuses a wrong checksum and installs nothing", () => {
    expect(install("0".repeat(64)).stderr).toContain("checksum mismatch");
    expect(existsSync(installed())).toBe(false);
  });
});
