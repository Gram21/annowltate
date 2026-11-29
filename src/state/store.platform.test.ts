import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docSave: vi.fn(() => Promise.resolve()),
  docSaveAs: vi.fn(() => Promise.resolve(true)),
  docClose: vi.fn((_doc: number, _message: string, _labels: string[]) => Promise.resolve(true)),
  docSetView: vi.fn(() => Promise.resolve()),
  appQuit: vi.fn(() => Promise.resolve()),
  sigList: vi.fn(() => Promise.resolve([])),
  appReady: vi.fn(() => Promise.resolve(null)),
}));
const handlers = vi.hoisted(() => new Map<string, (e: { payload: unknown }) => void>());
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, cb: (e: { payload: unknown }) => void) => {
    handlers.set(name, cb);
    return Promise.resolve(() => handlers.delete(name));
  },
}));

type Store = typeof import("./store");
let store: Store;

beforeAll(async () => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
  store = await import("./store");
  store.subscribeDocs();
});

beforeEach(() => {
  Object.values(ipc).forEach((f) => f.mockClear());
  ipc.docClose.mockResolvedValue(true);
  store.useStore.setState({ tabs: [{ id: 1, title: "a.pdf" }, { id: 2, title: "b.pdf" }], active: 1, dirty: {}, docs: {}, views: {} });
});

test("REQ-PLT-70 file.save writes the active document", () => {
  store.run("save");
  expect(ipc.docSave).toHaveBeenCalledWith(1);
});

test("REQ-PLT-80 file.saveAs asks for a new file and then closes the old tab", async () => {
  store.run("saveAs");
  await vi.waitFor(() => expect(ipc.docClose).toHaveBeenCalledWith(1, expect.any(String), expect.any(Array)));
  expect(ipc.docSaveAs).toHaveBeenCalledWith(1);
});

test("REQ-PLT-80 a cancelled save as keeps the tab open", async () => {
  ipc.docSaveAs.mockResolvedValueOnce(false);
  store.run("saveAs");
  await Promise.resolve();
  await Promise.resolve();
  expect(ipc.docClose).not.toHaveBeenCalled();
});

test("REQ-PLT-120 closing a tab asks the backend with save, discard and cancel labels; cancel keeps the tab", async () => {
  ipc.docClose.mockResolvedValueOnce(false);
  expect(await store.closeDoc(1)).toBe(false);
  expect(ipc.docClose.mock.calls[0]![2]).toHaveLength(3);
  expect(store.useStore.getState().tabs.map((t) => t.id)).toEqual([1, 2]);
});

test("REQ-PLT-120 closing the application asks for each dirty tab and quits when none cancels", async () => {
  store.useStore.setState({ dirty: { 1: true, 2: true } });
  handlers.get("app:close_requested")!({ payload: null });
  await vi.waitFor(() => expect(ipc.appQuit).toHaveBeenCalled());
  expect(ipc.docClose.mock.calls.map((c) => c[0])).toEqual([1, 2]);
});

test("REQ-PLT-120 cancel on one dirty tab stops the application from quitting", async () => {
  store.useStore.setState({ dirty: { 1: true, 2: true } });
  ipc.docClose.mockResolvedValueOnce(false);
  handlers.get("app:close_requested")!({ payload: null });
  await vi.waitFor(() => expect(ipc.docClose).toHaveBeenCalledTimes(1));
  await Promise.resolve();
  expect(ipc.appQuit).not.toHaveBeenCalled();
});

test("REQ-PLT-110 the dirty event marks and unmarks the tab", () => {
  handlers.get("doc:dirty")!({ payload: { doc: 2, dirty: true } });
  expect(store.useStore.getState().dirty[2]).toBe(true);
  handlers.get("doc:dirty")!({ payload: { doc: 2, dirty: false } });
  expect(store.useStore.getState().dirty[2]).toBeUndefined();
});
