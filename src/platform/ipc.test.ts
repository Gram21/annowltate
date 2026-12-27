import { beforeEach, expect, test, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/event", () => ({ listen }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "win-2" }) }));

import { docFormFlatten, docFormReset, fetchTile, onCloseRequested, onMenuCommand, sessionRestoreLast, sessionSave } from "./ipc";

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

test("REQ-TAB-130 event listeners only hear events for their own window", () => {
  onCloseRequested(() => {});
  onMenuCommand(() => {});
  expect(listen).toHaveBeenCalledWith("app:close_requested", expect.any(Function), { target: "win-2" });
  expect(listen).toHaveBeenCalledWith("menu:command", expect.any(Function), { target: "win-2" });
});

test("fetchTile validates buffer length and tile dimensions", async () => {
  const mkRes = (buf: ArrayBuffer) => ({ ok: true, arrayBuffer: async () => buf });
  vi.stubGlobal("fetch", vi.fn()
    .mockResolvedValueOnce(mkRes(new ArrayBuffer(4)))
    .mockResolvedValueOnce(mkRes(new Uint32Array([0, 2, 0, 0]).buffer))
    .mockResolvedValueOnce(mkRes(new Uint32Array([2, 2, 0]).buffer)));
  expect(await fetchTile(1, 0, 0, 1, 0, 0)).toBeNull();
  expect(await fetchTile(1, 0, 0, 1, 0, 0)).toBeNull();
  expect(await fetchTile(1, 0, 0, 1, 0, 0)).toBeNull();
  vi.unstubAllGlobals();
});
