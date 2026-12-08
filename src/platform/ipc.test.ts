import { beforeEach, expect, test, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { docFormFlatten, docFormReset, sessionRestoreLast, sessionSave } from "./ipc";

beforeEach(() => invoke.mockClear());

test("REQ-FRM-70 reset sends doc_form_reset with the document id", async () => {
  await docFormReset(3);
  expect(invoke).toHaveBeenCalledWith("doc_form_reset", { doc: 3 });
});

test("REQ-FRM-80 flatten sends doc_form_flatten with the document id", async () => {
  await docFormFlatten(3);
  expect(invoke).toHaveBeenCalledWith("doc_form_flatten", { doc: 3 });
});

test("REQ-TAB-75 a tab name survives the session round trip and old sessions still load", async () => {
  const tab = { doc: 1, path: "/a.pdf", title: "a.pdf", status: "open", group: null, pinned: false, page: 0, zoom: 1 };
  invoke.mockImplementationOnce(async () => ({ tabs: [{ ...tab, name: "Intro" }], groups: [], active: 1 }) as never);
  const restored = await sessionRestoreLast();
  expect(restored?.tabs[0]?.name).toBe("Intro");

  await sessionSave({ tabs: [{ doc: 1, group: null, pinned: false, page: 0, zoom: 1, name: restored?.tabs[0]?.name }], groups: [], active: 1 });
  expect(invoke).toHaveBeenLastCalledWith("session_save", { session: { tabs: [{ doc: 1, group: null, pinned: false, page: 0, zoom: 1, name: "Intro" }], groups: [], active: 1 } });

  invoke.mockImplementationOnce(async () => ({ tabs: [tab], groups: [], active: 1 }) as never);
  expect((await sessionRestoreLast())?.tabs[0]?.name).toBeUndefined();
});
