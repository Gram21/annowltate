import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const yml = readFileSync(".github/workflows/release.yml", "utf8");

test("REQ-PLT-40 bundle targets include DMG, NSIS, deb, rpm and AppImage", () => {
  expect(conf.bundle.active).toBe(true);
  expect(conf.bundle.targets).toBe("all");
});

test("REQ-PLT-40 bundle ships pinned pdfium and Tesseract resources", () => {
  expect(conf.bundle.resources).toEqual({
    "../vendor/pdfium/current": "pdfium",
    "../vendor/tesseract/current": "tesseract",
  });
  expect(readFileSync("scripts/tesseract/vendor.sh", "utf8")).toMatch(/out=vendor\/tesseract\/current/);
  expect(readFileSync("scripts/pdfium/fetch.sh", "utf8")).toMatch(/vendor\/pdfium\/current/);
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
