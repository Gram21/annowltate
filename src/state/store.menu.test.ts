import { afterEach, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  languageGet: vi.fn(() => Promise.resolve("")),
  languageSet: vi.fn((_language: string) => Promise.resolve()),
  menuSet: vi.fn((_locale: string, _keys: Record<string, string>, _disabled: string[]) => Promise.resolve()),
  onMenuCommand: vi.fn((_cb: (id: string) => void) => Promise.resolve(() => undefined)),
}));
const up = vi.hoisted(() => ({ updateCheck: vi.fn(() => Promise.resolve(null)), updateInstall: vi.fn(), updateRelaunch: vi.fn() }));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));
vi.mock("../platform/updater", () => up);

import { initLanguage, saveLanguage, subscribeMenu, useStore } from "./store";

beforeEach(() => {
  vi.clearAllMocks();
  vi.stubGlobal("window", new EventTarget());
});

afterEach(() => {
  vi.unstubAllGlobals();
});

const lastMenu = () => ipc.menuSet.mock.calls.at(-1)!;

test("REQ-CFG-60 a language change rebuilds the native menu in that language", async () => {
  const off = subscribeMenu();
  await saveLanguage("de");
  expect(ipc.languageSet).toHaveBeenCalledWith("de");
  expect(lastMenu()[0]).toBe("de");
  expect(useStore.getState().locale).toBe("de");
  off();
});

test("REQ-CFG-60 the menu starts in the system language when no language is stored", async () => {
  vi.stubGlobal("navigator", { language: "de-DE" });
  const off = subscribeMenu();
  await initLanguage();
  expect(lastMenu()[0]).toBe("de-DE");
  off();
});

test("REQ-CFG-65 the native menu gets the profile shortcuts and disables document commands without a document", () => {
  useStore.setState({ active: null });
  const off = subscribeMenu();
  const [, keys, disabled] = lastMenu();
  expect(keys).toMatchObject({ open: "mod+o", save: "mod+s", "tab.close": "mod+w", settings: "mod+,", zoomIn: "mod+=" });
  expect(disabled).toEqual(expect.arrayContaining(["save", "file.print", "undo", "zoomIn", "redact", "ribbon.sign"]));
  expect(disabled).not.toContain("open");
  expect(disabled).not.toContain("settings");
  useStore.setState({ active: 1 });
  expect(lastMenu()[2]).toEqual([]);
  const calls = ipc.menuSet.mock.calls.length;
  useStore.setState({ zoom: 2 });
  expect(ipc.menuSet).toHaveBeenCalledTimes(calls);
  window.dispatchEvent(new Event("focus"));
  expect(ipc.menuSet).toHaveBeenCalledTimes(calls + 1);
  off();
  useStore.setState({ active: null });
});

test("REQ-CFG-60 a native menu command runs the matching command", async () => {
  const off = subscribeMenu();
  const onCommand = ipc.onMenuCommand.mock.calls[0]?.[0];
  expect(onCommand).toBeDefined();
  onCommand?.("help.checkUpdates");
  await vi.waitFor(() => expect(up.updateCheck).toHaveBeenCalledTimes(1));
  off();
});
