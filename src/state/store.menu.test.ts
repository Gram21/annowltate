import { afterEach, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  languageGet: vi.fn(() => Promise.resolve("")),
  languageSet: vi.fn((_language: string) => Promise.resolve()),
  menuLanguageSet: vi.fn((_locale: string) => Promise.resolve()),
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
});

afterEach(() => {
  vi.unstubAllGlobals();
});

test("REQ-CFG-60 a language change rebuilds the native menu in that language", async () => {
  await saveLanguage("de");
  expect(ipc.languageSet).toHaveBeenCalledWith("de");
  expect(ipc.menuLanguageSet).toHaveBeenLastCalledWith("de");
  expect(useStore.getState().locale).toBe("de");
});

test("REQ-CFG-60 the menu starts in the system language when no language is stored", async () => {
  vi.stubGlobal("navigator", { language: "de-DE" });
  await initLanguage();
  expect(ipc.menuLanguageSet).toHaveBeenLastCalledWith("de-DE");
});

test("REQ-CFG-60 a native menu command runs the matching command", async () => {
  const off = subscribeMenu();
  const onCommand = ipc.onMenuCommand.mock.calls[0]?.[0];
  expect(onCommand).toBeDefined();
  onCommand?.("help.checkUpdates");
  await vi.waitFor(() => expect(up.updateCheck).toHaveBeenCalledTimes(1));
  off();
});
