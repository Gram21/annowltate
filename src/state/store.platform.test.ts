import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docSave: vi.fn(() => Promise.resolve()),
  docSaveAs: vi.fn(() => Promise.resolve(true)),
  docClose: vi.fn((_doc: number, _message: string, _labels: string[]) => Promise.resolve(true)),
  docSetView: vi.fn(() => Promise.resolve()),
  appQuit: vi.fn(() => Promise.resolve()),
  sigList: vi.fn(() => Promise.resolve([])),
  appReady: vi.fn(() => Promise.resolve(null)),
  docPagesMove: vi.fn(() => Promise.resolve()),
  sessionSave: vi.fn(() => Promise.resolve()),
  docPagesSplit: vi.fn(() => Promise.resolve(true)),
  docPagesInsertFiles: vi.fn(() => Promise.resolve(true)),
  filesMerge: vi.fn(() => Promise.resolve(true)),
  windowLabel: vi.fn(() => "main"),
  windowClose: vi.fn(() => Promise.resolve()),
  tabAdopt: vi.fn((_doc: number) => Promise.resolve<unknown>(null)),
  sessionRestoreLast: vi.fn(() => Promise.resolve<unknown>(null)),
}));
const handlers = vi.hoisted(() => new Map<string, (e: { payload: unknown }) => void>());
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ label: "main" }) }));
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

test("REQ-PLT-70 a failed save shows an error banner", async () => {
  ipc.docSave.mockRejectedValueOnce({ detail: "disk full" } as never);
  store.run("save");
  await vi.waitFor(() => expect(store.useStore.getState().docError).toEqual({ key: "doc.saveFailed", detail: "disk full" }));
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

test("REQ-PGE-30 page.moveTo asks for a position and moves the selected pages there", () => {
  store.useStore.getState().upsert({ id: 1, rev: 0, title: "a", pages: Array.from({ length: 6 }, () => ({ width: 1, height: 1 })) }, true);
  store.useStore.setState({ active: 1, picked: { pages: [4, 5], anchor: 4 }, current: 4 });
  store.run("movePageTo");
  expect(store.useStore.getState().pageAsk).toBe("movePageTo");
  store.applyPageAsk(2);
  expect(ipc.docPagesMove).toHaveBeenCalledWith(1, [4, 5], 1);
  expect(store.useStore.getState().pageAsk).toBeNull();
  store.applyPageAsk(0);
  expect(ipc.docPagesMove).toHaveBeenCalledTimes(1);
});

test("REQ-PGE-90 file.split asks for N and writes one block per N pages", () => {
  store.useStore.getState().upsert({ id: 1, rev: 0, title: "a", pages: Array.from({ length: 5 }, () => ({ width: 1, height: 1 })) }, true);
  store.useStore.setState({ active: 1 });
  store.run("splitEvery");
  store.applyPageAsk(2);
  expect(ipc.docPagesSplit).toHaveBeenCalledWith(1, [[0, 1], [2, 3], [4]]);
});

test("REQ-PGE-70 file.merge creates a new document and does not append to the open one", () => {
  store.run("mergeFiles");
  expect(ipc.filesMerge).toHaveBeenCalledTimes(1);
  expect(ipc.docPagesInsertFiles).not.toHaveBeenCalled();
});

test("REQ-SYN-30 a forward search target activates its tab and is marked for two seconds", () => {
  vi.useFakeTimers();
  store.useStore.setState({ docs: { 2: { id: 2, rev: 0, title: "b", pages: [{ width: 600, height: 800 }, { width: 600, height: 800 }] } } });
  handlers.get("synctex:target")!({ payload: { doc: 2, page: 1, rect: [1, 2, 3, 4] } });
  expect(store.useStore.getState().active).toBe(2);
  expect(store.useStore.getState().synctex).toEqual({ doc: 2, page: 1, rect: [1, 2, 3, 4] });
  vi.advanceTimersByTime(1999);
  expect(store.useStore.getState().synctex).not.toBeNull();
  vi.advanceTimersByTime(1);
  expect(store.useStore.getState().synctex).toBeNull();
  vi.useRealTimers();
});

test("REQ-SYN-30 a forward search target scrolls to its page once the page is rendered", () => {
  vi.useFakeTimers();
  store.useStore.setState({ docs: { 2: { id: 2, rev: 0, title: "b", pages: [{ width: 600, height: 800 }, { width: 600, height: 800 }] } } });
  handlers.get("synctex:target")!({ payload: { doc: 2, page: 1, rect: [1, 2, 3, 4] } });
  const el = { scrollIntoView: vi.fn() };
  vi.stubGlobal("document", { getElementById: (id: string) => (id === "page-1" ? el : null), querySelector: () => null });
  vi.advanceTimersByTime(0);
  expect(el.scrollIntoView).toHaveBeenCalled();
  vi.useRealTimers();
});

test("REQ-TAB-120 closing a group closes each tab of the group under the close guard and leaves other tabs", async () => {
  store.useStore.setState({ tabs: [{ id: 1, title: "a.pdf", groupId: "g" }, { id: 2, title: "b.pdf", groupId: "g" }, { id: 3, title: "c.pdf" }], groups: [{ id: "g", name: "G", color: "#c00", collapsed: false }], active: 1 });
  await store.closeGroup("g");
  expect(ipc.docClose.mock.calls.map((c) => c[0])).toEqual([1, 2]);
  expect(store.useStore.getState().tabs.map((t) => t.id)).toEqual([3]);
});

test("REQ-TAB-120 cancel on one tab of the group keeps the remaining tabs of the group", async () => {
  store.useStore.setState({ tabs: [{ id: 1, title: "a.pdf", groupId: "g" }, { id: 2, title: "b.pdf", groupId: "g" }], groups: [{ id: "g", name: "G", color: "#c00", collapsed: false }], active: 1 });
  ipc.docClose.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
  await store.closeGroup("g");
  expect(store.useStore.getState().tabs.map((t) => t.id)).toEqual([2]);
});

test("REQ-TAB-130 a detached window adopts its document instead of restoring the session", async () => {
  ipc.windowLabel.mockReturnValueOnce("doc-5");
  ipc.tabAdopt.mockResolvedValueOnce({ id: 5, rev: 1, title: "e.pdf", pages: [{ width: 600, height: 800 }] });
  store.subscribeDocs();
  await vi.waitFor(() => expect(store.useStore.getState().tabs.map((t) => t.id)).toContain(5));
  expect(ipc.tabAdopt).toHaveBeenCalledWith(5);
  expect(ipc.appReady).not.toHaveBeenCalled();
});

test("REQ-TAB-164 the restore last session command adds the saved tabs and keeps the open ones", async () => {
  ipc.sessionRestoreLast.mockResolvedValueOnce({ tabs: [{ doc: 9, path: "/x/c.pdf", title: "c.pdf", status: "pending", group: null, pinned: false, page: 2, zoom: 1 }], groups: [], active: 9 });
  store.useStore.setState({ sessionAsk: true });
  store.run("session.restore");
  await vi.waitFor(() => expect(store.useStore.getState().tabs.map((t) => t.id)).toContain(9));
  expect(store.useStore.getState().tabs.map((t) => t.id)).toEqual([1, 2, 9]);
  expect(store.useStore.getState()).toMatchObject({ active: 9, sessionAsk: false });
});

test("REQ-TAB-164 the restore last session command does nothing when no session was saved", async () => {
  store.run("session.restore");
  await vi.waitFor(() => expect(ipc.sessionRestoreLast).toHaveBeenCalled());
  expect(store.useStore.getState().tabs.map((t) => t.id)).toEqual([1, 2]);
});

test("REQ-TAB-130 closing a detached window closes its document and window, not the application", async () => {
  ipc.windowLabel.mockReturnValueOnce("doc-5");
  ipc.tabAdopt.mockResolvedValueOnce({ id: 5, rev: 1, title: "e.pdf", pages: [{ width: 600, height: 800 }] });
  store.subscribeDocs();
  await vi.waitFor(() => expect(store.useStore.getState().tabs.map((t) => t.id)).toContain(5));
  handlers.get("app:close_requested")!({ payload: null });
  await vi.waitFor(() => expect(ipc.windowClose).toHaveBeenCalled());
  expect(ipc.docClose).toHaveBeenCalledWith(5, expect.any(String), expect.any(Array));
  expect(ipc.appQuit).not.toHaveBeenCalled();
});
