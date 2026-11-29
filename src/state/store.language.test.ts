import { expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  languageGet: vi.fn(async () => "de"),
  languageSet: vi.fn(async (_language: string) => undefined),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { initLanguage, saveLanguage, useStore } from "./store";

test("REQ-CFG-50 the stored language is loaded at start and the system default applies when none is stored", async () => {
  vi.stubGlobal("navigator", { language: "fr-FR" });
  await initLanguage();
  expect(useStore.getState().locale).toBe("de");
  ipc.languageGet.mockResolvedValueOnce("");
  await initLanguage();
  expect(useStore.getState().locale).toBe("en");
});

test("REQ-CFG-50 choosing a language persists it through the settings IPC and applies it at once", async () => {
  vi.stubGlobal("navigator", { language: "de-DE" });
  await saveLanguage("en");
  expect(ipc.languageSet).toHaveBeenCalledWith("en");
  expect(useStore.getState().locale).toBe("en");
  await saveLanguage("");
  expect(ipc.languageSet).toHaveBeenLastCalledWith("");
  expect(useStore.getState().locale).toBe("de-DE");
});
