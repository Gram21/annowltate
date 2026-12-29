// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from "vitest";
import { defaultSettings } from "../model/profiles";

const up = vi.hoisted(() => ({
  updateCheck: vi.fn(),
  updateInstall: vi.fn(),
  updateRelaunch: vi.fn(async () => undefined),
  updateReleaseNotes: vi.fn(),
}));
vi.mock("../platform/updater", () => up);

const { checkForUpdates, closeUpdateDetails, dismissUpdate, installUpdate, loadUpdateReleaseNotes, openUpdateDetails, run, skipUpdate, useStore } = await import("./store");
const initial = useStore.getState();

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  up.updateCheck.mockResolvedValue(null);
  up.updateInstall.mockResolvedValue(undefined);
  up.updateReleaseNotes.mockResolvedValue([]);
  useStore.setState(initial, true);
  useStore.setState({ settings: defaultSettings() });
});

test("REQ-PLT-50 a startup check shows the available release", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", currentVersion: "1.0.0", notes: "Fixes" });
  await checkForUpdates(false);
  expect(useStore.getState().update).toMatchObject({ phase: "available", version: "1.2.3", currentVersion: "1.0.0", notes: "Fixes" });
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

test("REQ-PLT-50 later hides the banner and closes details", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "1.2.3", notes: "" });
  await checkForUpdates(false);
  openUpdateDetails();
  expect(useStore.getState().updateDetailsOpen).toBe(true);
  dismissUpdate();
  expect(useStore.getState().update.phase).toBe("idle");
  expect(useStore.getState().updateDetailsOpen).toBe(false);
});

test("REQ-PLT-50 skipUpdate persists skippedVersion and suppresses startup notifications until a newer version is released", async () => {
  up.updateCheck.mockResolvedValueOnce({ version: "0.8.0", currentVersion: "0.7.0", notes: "" });
  await checkForUpdates(false);
  skipUpdate();
  expect(useStore.getState().update.phase).toBe("idle");
  expect(useStore.getState().updateDetailsOpen).toBe(false);
  expect(useStore.getState().settings.skippedVersion).toBe("0.8.0");
  expect(JSON.parse(localStorage.getItem("settings")!).skippedVersion).toBe("0.8.0");

  // Same version stays suppressed on startup check
  up.updateCheck.mockResolvedValueOnce({ version: "0.8.0", currentVersion: "0.7.0", notes: "" });
  await checkForUpdates(false);
  expect(useStore.getState().update.phase).toBe("idle");

  // Manual check still informs the user if they explicitly check
  up.updateCheck.mockResolvedValueOnce({ version: "0.8.0", currentVersion: "0.7.0", notes: "" });
  await checkForUpdates(true);
  expect(useStore.getState().update).toMatchObject({ phase: "available", version: "0.8.0" });

  // Newer release notifies again on startup check
  dismissUpdate();
  up.updateCheck.mockResolvedValueOnce({ version: "0.8.1", currentVersion: "0.7.0", notes: "" });
  await checkForUpdates(false);
  expect(useStore.getState().update).toMatchObject({ phase: "available", version: "0.8.1" });
});

test("REQ-PLT-50 openUpdateDetails loads release notes between versions once and falls back or errors cleanly", async () => {
  const entries = [
    { version: "0.8.0", date: "2026-12-29", body: "### Added\n- Fast" },
    { version: "0.7.2", date: "2026-12-22", body: "### Fixed\n- Tiles" },
  ];
  up.updateCheck.mockResolvedValueOnce({ version: "0.8.0", currentVersion: "0.7.0", notes: "" });
  await checkForUpdates(false);
  up.updateReleaseNotes.mockResolvedValueOnce(entries);

  openUpdateDetails();
  expect(useStore.getState().updateDetailsOpen).toBe(true);
  await vi.waitFor(() => expect(useStore.getState().update.notesStatus).toBe("loaded"));
  expect(up.updateReleaseNotes).toHaveBeenCalledWith("0.7.0", "0.8.0");
  expect(useStore.getState().update.releaseNotes).toEqual(entries);

  // Closing and reopening uses cached notes
  closeUpdateDetails();
  openUpdateDetails();
  expect(up.updateReleaseNotes).toHaveBeenCalledTimes(1);

  // Error with no inline notes enters error state and can retry
  up.updateCheck.mockResolvedValueOnce({ version: "0.9.0", currentVersion: "0.7.0", notes: "" });
  await checkForUpdates(false);
  up.updateReleaseNotes.mockRejectedValueOnce(new Error("offline"));
  openUpdateDetails();
  await vi.waitFor(() => expect(useStore.getState().update.notesStatus).toBe("error"));

  up.updateReleaseNotes.mockResolvedValueOnce([{ version: "0.9.0", date: null, body: "- Retried" }]);
  await loadUpdateReleaseNotes(true);
  expect(useStore.getState().update.notesStatus).toBe("loaded");
  expect(useStore.getState().update.releaseNotes).toEqual([{ version: "0.9.0", date: null, body: "- Retried" }]);

  // Error with inline notes falls back to inline notes
  up.updateCheck.mockResolvedValueOnce({ version: "1.0.0", currentVersion: "0.7.0", notes: "Inline fallback" });
  await checkForUpdates(false);
  up.updateReleaseNotes.mockRejectedValueOnce(new Error("rate limited"));
  openUpdateDetails();
  await vi.waitFor(() => expect(useStore.getState().update.notesStatus).toBe("loaded"));
  expect(useStore.getState().update.releaseNotes).toEqual([{ version: "1.0.0", date: null, body: "Inline fallback" }]);
});

test("REQ-PLT-50 the Help menu command runs a manual check", async () => {
  run("help.checkUpdates");
  await vi.waitFor(() => expect(up.updateCheck).toHaveBeenCalledTimes(1));
});
