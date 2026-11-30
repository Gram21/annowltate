// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from "vitest";
import { defaultSettings } from "../model/profiles";

const up = vi.hoisted(() => ({ updateCheck: vi.fn(), updateInstall: vi.fn(), updateRelaunch: vi.fn(async () => undefined) }));
vi.mock("../platform/updater", () => up);

const { checkForUpdates, dismissUpdate, installUpdate, run, useStore } = await import("./store");
const initial = useStore.getState();

beforeEach(() => {
  vi.clearAllMocks();
  up.updateCheck.mockResolvedValue(null);
  up.updateInstall.mockResolvedValue(undefined);
  useStore.setState(initial, true);
  useStore.setState({ settings: defaultSettings() });
});

test("REQ-PLT-50 a startup check shows the available release", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", notes: "Fixes" });
  await checkForUpdates(false);
  expect(useStore.getState().update).toMatchObject({ phase: "available", version: "1.2.3", notes: "Fixes" });
});

test("REQ-PLT-60 a startup check makes no update request when the opt-out is set", async () => {
  useStore.setState({ settings: { ...defaultSettings(), update_check: false } });
  await checkForUpdates(false);
  expect(up.updateCheck).not.toHaveBeenCalled();
  expect(useStore.getState().update.phase).toBe("idle");
});

test("REQ-PLT-60 a manual check still runs when the opt-out is set", async () => {
  useStore.setState({ settings: { ...defaultSettings(), update_check: false } });
  await checkForUpdates(true);
  expect(up.updateCheck).toHaveBeenCalledTimes(1);
  expect(useStore.getState().update.phase).toBe("upToDate");
});

test("REQ-PLT-50 a failed startup check stays silent", async () => {
  up.updateCheck.mockRejectedValueOnce(new Error("offline"));
  await checkForUpdates(false);
  expect(useStore.getState().update.phase).toBe("idle");
});

test("REQ-PLT-50 a failed manual check shows an error", async () => {
  up.updateCheck.mockRejectedValueOnce(new Error("offline"));
  await checkForUpdates(true);
  expect(useStore.getState().update.phase).toBe("error");
});

test("REQ-PLT-50 a manual check reports when the app is current", async () => {
  await checkForUpdates(true);
  expect(useStore.getState().update.phase).toBe("upToDate");
});

test("REQ-PLT-50 an update is installed only after the user asks", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", notes: "" });
  await checkForUpdates(false);
  expect(up.updateInstall).not.toHaveBeenCalled();
  await installUpdate();
  expect(up.updateInstall).toHaveBeenCalledTimes(1);
  expect(up.updateRelaunch).toHaveBeenCalledTimes(1);
});

test("REQ-PLT-50 install reports progress and relaunches after the install", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", notes: "" });
  await checkForUpdates(false);
  up.updateInstall.mockImplementationOnce(async (onProgress: (f: number | null) => void) => onProgress(0.5));
  await installUpdate();
  expect(useStore.getState().update.progress).toBe(0.5);
  expect(up.updateRelaunch).toHaveBeenCalled();
});

test("REQ-PLT-50 a failed install shows an error and does not relaunch", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", notes: "" });
  await checkForUpdates(false);
  up.updateInstall.mockRejectedValueOnce(new Error("bad signature"));
  await installUpdate();
  expect(useStore.getState().update.phase).toBe("error");
  expect(up.updateRelaunch).not.toHaveBeenCalled();
});

test("REQ-PLT-50 later hides the banner", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", notes: "" });
  await checkForUpdates(false);
  dismissUpdate();
  expect(useStore.getState().update.phase).toBe("idle");
});

test("REQ-PLT-50 the Help menu command runs a manual check", async () => {
  run("help.checkUpdates");
  await vi.waitFor(() => expect(up.updateCheck).toHaveBeenCalledTimes(1));
});
