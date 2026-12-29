import { expect, test, vi } from "vitest";

const plugin = vi.hoisted(() => ({ check: vi.fn(), relaunch: vi.fn(async () => undefined), invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: plugin.invoke }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: plugin.check }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: plugin.relaunch }));

const { updateCheck, updateInstall, updateRelaunch, updateReleaseNotes } = await import("./updater");

test("REQ-PLT-50 check maps a found release to its version, currentVersion and notes", async () => {
  plugin.check.mockResolvedValueOnce({ version: "1.2.3", currentVersion: "1.0.0", body: "Fixes", downloadAndInstall: vi.fn() });
  await expect(updateCheck()).resolves.toEqual({ version: "1.2.3", currentVersion: "1.0.0", notes: "Fixes" });
});

test("REQ-PLT-50 updateReleaseNotes invokes the backend command and validates entries", async () => {
  const entries = [{ version: "1.2.3", date: "2026-12-29", body: "- Fast" }];
  plugin.invoke.mockResolvedValueOnce(entries);
  await expect(updateReleaseNotes("1.0.0", "1.2.3")).resolves.toEqual(entries);
  expect(plugin.invoke).toHaveBeenCalledWith("update_release_notes", { from: "1.0.0", to: "1.2.3" });
});

test("REQ-PLT-50 check returns null when no newer release exists", async () => {
  plugin.check.mockResolvedValueOnce(null);
  await expect(updateCheck()).resolves.toBeNull();
});

test("REQ-PLT-50 install reports the download fraction, or null without a size", async () => {
  const sized = vi.fn(async (cb: (e: unknown) => void) => {
    cb({ event: "Started", data: { contentLength: 100 } });
    cb({ event: "Progress", data: { chunkLength: 25 } });
    cb({ event: "Progress", data: { chunkLength: 75 } });
    cb({ event: "Finished" });
  });
  plugin.check.mockResolvedValueOnce({ version: "1.2.3", downloadAndInstall: sized });
  await updateCheck();
  const onProgress = vi.fn();
  await updateInstall(onProgress);
  expect(onProgress.mock.calls).toEqual([[0.25], [1]]);

  const unsized = vi.fn(async (cb: (e: unknown) => void) => cb({ event: "Progress", data: { chunkLength: 10 } }));
  plugin.check.mockResolvedValueOnce({ version: "1.2.4", downloadAndInstall: unsized });
  await updateCheck();
  const onUnsized = vi.fn();
  await updateInstall(onUnsized);
  expect(onUnsized).toHaveBeenCalledWith(null);
});

test("REQ-PLT-50 install fails when no update was checked", async () => {
  plugin.check.mockResolvedValueOnce(null);
  await updateCheck();
  await expect(updateInstall(() => undefined)).rejects.toThrow("no pending update");
});

test("REQ-PLT-50 relaunch restarts through the process plugin", async () => {
  await updateRelaunch();
  expect(plugin.relaunch).toHaveBeenCalled();
});

test("updateInstall captures the pending update so a concurrent updateCheck cannot clobber it", async () => {
  let finish: () => void = () => undefined;
  const firstInstall = vi.fn(() => new Promise<void>((r) => (finish = r)));
  plugin.check.mockResolvedValueOnce({ version: "1.2.5", downloadAndInstall: firstInstall });
  await updateCheck();
  const installing = updateInstall(() => undefined);
  plugin.check.mockResolvedValueOnce(null);
  await updateCheck();
  finish();
  await expect(installing).resolves.toBeUndefined();
  expect(firstInstall).toHaveBeenCalledTimes(1);
});
