import { expect, test } from "vitest";
import { PLATFORMS } from "./check-updater.mjs";
import { fragmentFor, mergeFragments, releaseAssetName, selectSignature } from "./updater-json.mjs";

const signature = Buffer.from("untrusted comment: signature from minisign\nRUQ...").toString("base64");
const assets = {
  "darwin-aarch64": "annowltate_0.0.1_aarch64.app.tar.gz",
  "darwin-x86_64": "annowltate_0.0.1_x64.app.tar.gz",
  "linux-x86_64": "annowltate_0.0.1_amd64.AppImage.tar.gz",
  "linux-aarch64": "annowltate_0.0.1_aarch64.AppImage.tar.gz",
  "windows-x86_64": "annowltate_0.0.1_x64-setup.exe",
};
const fragment = (platform) => ({
  platform,
  url: `https://github.com/Gram21/annowltate/releases/download/v0.0.1/${assets[platform]}`,
  signature,
});
const all = () => PLATFORMS.map(fragment);
const names = () => Object.values(assets);

test("REQ-NFR-160 each platform signs the updater artifact, not the installer", () => {
  expect(selectSignature("darwin-aarch64", ["annowltate.app.tar.gz.sig", "annowltate.dmg"])).toBe("annowltate.app.tar.gz.sig");
  expect(selectSignature("linux-x86_64", ["a.deb", "a.AppImage.tar.gz.sig", "a.AppImage.sig"])).toBe("a.AppImage.tar.gz.sig");
  expect(selectSignature("windows-x86_64", ["x.msi.zip.sig", "x-setup.exe.sig", "x.nsis.zip.sig"])).toBe("x.nsis.zip.sig");
});

test("REQ-NFR-160 a fragment fails without an updater signature or with two of them", () => {
  expect(() => selectSignature("linux-x86_64", ["a.deb"])).toThrow("linux-x86_64: no updater signature file");
  expect(() => selectSignature("windows-x86_64", ["a.nsis.zip.sig", "b.nsis.zip.sig"])).toThrow("several .nsis.zip.sig");
});

test("REQ-NFR-160 the macOS updater name matches the release asset name from tauri-action", () => {
  expect(releaseAssetName("annowltate.app.tar.gz", { productName: "annowltate", version: "0.0.1", platform: "darwin-aarch64" })).toBe(
    "annowltate_0.0.1_aarch64.app.tar.gz",
  );
  expect(releaseAssetName("annowltate.app.tar.gz", { productName: "annowltate", version: "0.0.1", platform: "darwin-x86_64" })).toBe(
    "annowltate_0.0.1_x64.app.tar.gz",
  );
  expect(releaseAssetName("a_b.AppImage.tar.gz", { productName: "x", version: "1", platform: "linux-x86_64" })).toBe("a_b.AppImage.tar.gz");
});

test("REQ-NFR-160 a fragment points at the release download URL and carries the signature", () => {
  const files = ["nsis/annowltate_0.0.1_x64-setup.nsis.zip.sig", "nsis/annowltate_0.0.1_x64-setup.nsis.zip"];
  const read = (file) => (file.endsWith(".sig") ? signature : "");
  expect(
    fragmentFor({ platform: "windows-x86_64", files, read, tag: "v0.0.1", repo: "Gram21/annowltate", productName: "annowltate" }),
  ).toEqual({
    platform: "windows-x86_64",
    url: "https://github.com/Gram21/annowltate/releases/download/v0.0.1/annowltate_0.0.1_x64-setup.nsis.zip",
    signature,
  });
});

test("REQ-NFR-160 the merged feed holds one entry per platform and passes the gate", () => {
  const { feed, errors } = mergeFragments(all(), { version: "0.0.1", pubDate: "2026-12-07T00:00:00.000Z", assetNames: names() });
  expect(errors).toEqual([]);
  expect(Object.keys(feed.platforms).sort()).toEqual([...PLATFORMS].sort());
  expect(feed).toMatchObject({ version: "0.0.1", notes: "", pub_date: "2026-12-07T00:00:00.000Z" });
});

test("REQ-NFR-160 the merge fails on a missing platform, a duplicate, an unknown platform or a missing asset", () => {
  const opts = { version: "0.0.1", pubDate: "x", assetNames: names() };
  expect(mergeFragments(all().slice(1), opts).errors).toEqual(["darwin-aarch64: no entry"]);
  expect(mergeFragments([...all(), fragment("linux-x86_64")], opts).errors).toEqual(["linux-x86_64: more than one fragment"]);
  expect(mergeFragments([...all(), { ...fragment("linux-x86_64"), platform: "plan9-x86_64" }], opts).errors).toEqual([
    "unknown platform plan9-x86_64",
  ]);
  expect(mergeFragments(all(), { ...opts, assetNames: names().slice(1) }).errors).toEqual([
    "darwin-aarch64: annowltate_0.0.1_aarch64.app.tar.gz is not a release asset",
  ]);
});
