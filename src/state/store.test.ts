import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ docSearch: vi.fn(), docClose: vi.fn(), tabReopen: vi.fn() }));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

type Store = typeof import("./store");
let store: Store;
const view = { clientWidth: 0, clientHeight: 0 };

beforeAll(async () => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
  vi.stubGlobal("document", {
    getElementById: () => null,
    querySelector: (sel: string) => (sel === "main.view" ? view : null),
  });
  vi.stubGlobal("getComputedStyle", () => ({ paddingLeft: "16px", paddingRight: "16px", paddingTop: "16px", paddingBottom: "16px" }));
  store = await import("./store");
});

beforeEach(() => {
  store.useStore.setState({ tabs: [], groups: [], active: null, closed: [], docs: {}, views: {}, current: 0, zoom: 1, find: null, history: { back: [], forward: [] }, mode: "continuous", returnMode: "continuous" });
  ipc.docSearch.mockReset().mockResolvedValue([]);
  ipc.docClose.mockReset().mockResolvedValue(true);
  ipc.tabReopen.mockReset().mockResolvedValue(null);
});

const open = (id: number, pages = 5) =>
  store.useStore.getState().upsert({ id, rev: 0, title: `d${id}`, pages: Array.from({ length: pages }, () => ({ width: 600, height: 800 })) }, true);

test("REQ-TAB-20 switching tabs restores the page and zoom of each tab", () => {
  const { useStore } = store;
  open(1);
  useStore.setState({ current: 3, zoom: 2 });
  open(2);
  expect(useStore.getState()).toMatchObject({ active: 2, current: 0 });
  useStore.getState().activate(1);
  expect(useStore.getState()).toMatchObject({ active: 1, current: 3, zoom: 2 });
});

test("REQ-TAB-20 tab.next wraps to the first tab", () => {
  open(1);
  open(2);
  store.run("tab.next");
  expect(store.useStore.getState().active).toBe(1);
});

test("REQ-TAB-60 tab.close does not close a pinned tab", async () => {
  open(1);
  store.useStore.getState().pin(1, true);
  store.run("tab.close");
  await Promise.resolve();
  expect(ipc.docClose).not.toHaveBeenCalled();
  expect(store.useStore.getState().tabs).toHaveLength(1);
});

test("REQ-TAB-50 drop moves a tab to the target position and REQ-TAB-110 joins a group", () => {
  const { useStore } = store;
  open(1);
  open(2);
  open(3);
  useStore.getState().reorder(3, 0);
  expect(useStore.getState().tabs.map((t) => t.id)).toEqual([3, 1, 2]);
  useStore.getState().groupTab(1);
  const gid = useStore.getState().groups[0]!.id;
  useStore.getState().setGroup(2, gid);
  expect(useStore.getState().tabs.find((t) => t.id === 2)?.groupId).toBe(gid);
  useStore.getState().setGroup(2, undefined);
  expect(useStore.getState().tabs.find((t) => t.id === 2)?.groupId).toBeUndefined();
});

test("REQ-TAB-70 reopened tab takes the old position and becomes active", async () => {
  const { useStore } = store;
  open(1);
  open(2);
  open(3);
  useStore.getState().close(2);
  ipc.tabReopen.mockResolvedValue(7);
  useStore.getState().reopenClosed();
  open(7);
  await vi.waitFor(() => expect(useStore.getState().closed).toEqual([]));
  expect(useStore.getState().tabs.map((t) => t.id)).toEqual([1, 7, 3]);
  expect(useStore.getState().active).toBe(7);
});

test("REQ-TAB-150 a file reloaded in a background tab is marked until the tab is shown", () => {
  const { useStore } = store;
  open(1);
  open(2);
  const info = { id: 1, rev: 1, title: "d1", pages: [{ width: 600, height: 800 }] };
  useStore.getState().upsert(info, false);
  expect(useStore.getState().reloaded).toEqual({ 1: true });
  useStore.getState().activate(1);
  expect(useStore.getState().reloaded).toEqual({});
});

test("REQ-TAB-150 a reload of the active tab is not marked", () => {
  const { useStore } = store;
  open(1);
  useStore.getState().upsert({ id: 1, rev: 1, title: "d1", pages: [{ width: 600, height: 800 }] }, false);
  expect(useStore.getState().reloaded).toEqual({});
});

test("REQ-VIW-290 a search jump is recorded in the history", async () => {
  open(1);
  ipc.docSearch.mockResolvedValue([{ page: 3, rects: [[0, 0, 1, 1]] }]);
  await store.runSearch("term");
  expect(store.useStore.getState()).toMatchObject({ current: 3, history: { back: [0], forward: [] } });
});

test("REQ-VIW-210 a thumbnail opens its page in the previous view mode", () => {
  const { useStore } = store;
  open(1);
  useStore.getState().setMode("single");
  useStore.getState().setMode("grid");
  useStore.getState().openFromGrid(4);
  expect(useStore.getState()).toMatchObject({ mode: "single", current: 4 });
});

test("REQ-VIW-240 first and last page commands show the end pages", () => {
  open(1, 5);
  store.run("lastPage");
  expect(store.useStore.getState().current).toBe(4);
  store.run("firstPage");
  expect(store.useStore.getState().current).toBe(0);
});

test("REQ-VIW-120 fit width and fit page set the zoom from the view size", () => {
  open(1);
  Object.assign(view, { clientWidth: 1232, clientHeight: 432 });
  store.run("fitWidth");
  expect(store.useStore.getState().zoom).toBe(2);
  store.run("fitPage");
  expect(store.useStore.getState().zoom).toBe(0.5);
});
