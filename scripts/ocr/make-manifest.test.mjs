import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";
import { archivesIn, buildManifest, manifestFile } from "./make-manifest.mjs";

const manifest = {
  engine: {
    "linux-x86_64": { id: "tesseract", version: "", licence: "Apache-2.0", url: "", size: 0, sha256: null },
    "macos-aarch64": { id: "tesseract", version: "", licence: "Apache-2.0", url: "", size: 0, sha256: null },
  },
  languages: [{ id: "eng", version: "c", licence: "Apache-2.0", url: "https://raw.githubusercontent.com/x/eng", size: 1, sha256: "a" }],
};
const bytes = Buffer.from("archive bytes");
const sha = createHash("sha256").update(bytes).digest("hex");

test("REQ-OCR-120 release build fills the hash, size, version and URL of its own engine only", () => {
  const out = buildManifest(manifest, [{ key: "linux-x86_64", bytes, version: "4.1.1" }], "v1.2.3");
  expect(out.engine["linux-x86_64"]).toEqual({
    id: "tesseract",
    version: "4.1.1",
    licence: "Apache-2.0",
    url: "https://github.com/Gram21/annowltate/releases/download/v1.2.3/tesseract-linux-x86_64.tar.gz",
    size: bytes.length,
    sha256: sha,
  });
  expect(out.engine["macos-aarch64"]).toEqual(manifest.engine["macos-aarch64"]);
  expect(out.languages).toEqual(manifest.languages);
  expect(manifest.engine["linux-x86_64"].sha256).toBeNull();
});

test("REQ-OCR-120 build refuses an archive for an unknown platform, a missing version or a bad tag", () => {
  expect(() => buildManifest(manifest, [{ key: "plan9-amd64", bytes, version: "1" }], "v1.2.3")).toThrow("plan9-amd64");
  expect(() => buildManifest(manifest, [{ key: "linux-x86_64", bytes, version: "" }], "v1.2.3")).toThrow("version");
  expect(() => buildManifest(manifest, [{ key: "linux-x86_64", bytes, version: "1" }], "main")).toThrow("tag");
  expect(() => buildManifest(manifest, [{ key: "linux-x86_64", bytes, version: "1" }], "v1/../x")).toThrow("tag");
});

test("REQ-OCR-120 the committed manifest has an engine entry for every supported platform", () => {
  const shipped = JSON.parse(readFileSync(manifestFile, "utf8"));
  expect(Object.keys(shipped.engine).sort()).toEqual(["linux-aarch64", "linux-x86_64", "macos-aarch64", "macos-x86_64", "windows-x86_64"]);
  for (const c of [...Object.values(shipped.engine), ...shipped.languages]) {
    expect(c.licence).toBe("Apache-2.0");
  }
});

test("REQ-OCR-120 archivesIn finds archives for keys with an underscore", () => {
  const dir = mkdtempSync(join(tmpdir(), "tess-"));
  for (const key of ["linux-x86_64", "macos-aarch64"]) {
    writeFileSync(join(dir, `tesseract-${key}.tar.gz`), "x");
    writeFileSync(join(dir, `tesseract-${key}.version`), "4.1.1\n");
  }
  expect(archivesIn(dir).map((a) => a.key).sort()).toEqual(["linux-x86_64", "macos-aarch64"]);
});
