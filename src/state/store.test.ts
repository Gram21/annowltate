import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ docLiveSet: vi.fn(), docReloadDisk: vi.fn(), docSearch: vi.fn(), docClose: vi.fn(), docSetView: vi.fn(() => Promise.resolve()), settingsExport: vi.fn(), synctexInverse: vi.fn(), tabReopen: vi.fn(), tabLoad: vi.fn(), tabRelocate: vi.fn(), tabDetach: vi.fn(() => Promise.resolve()), tabMove: vi.fn(() => Promise.resolve()), docTextSpan: vi.fn(async () => ({ text: "alpha beta", rects: [], count: 10 })) }));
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
  store.useStore.setState({ tabs: [], groups: [], active: null, closed: [], docs: {}, views: {}, current: 0, zoom: 1, find: null, groupEdit: null, history: { back: [], forward: [] }, mode: "continuous", returnMode: "continuous" });
  ipc.docSearch.mockReset().mockResolvedValue([]);
  ipc.docClose.mockReset().mockResolvedValue(true);
  ipc.tabReopen.mockReset().mockResolvedValue(null);
  ipc.tabLoad.mockReset().mockResolvedValue(undefined);
  ipc.tabRelocate.mockReset().mockResolvedValue(true);
  store.useStore.setState({ placeholders: {} });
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

test("REQ-CFG-150 export hands the profile JSON and its file name to the native save dialog", async () => {
  ipc.settingsExport.mockResolvedValue(true);
  const profile = { name: "Mine", toolbar: [], shortcuts: {} };
  await expect(store.exportProfileFile(profile)).resolves.toBe(true);
  expect(ipc.settingsExport).toHaveBeenCalledWith("Mine.json", JSON.stringify(profile, null, 2));
});

test("REQ-TAB-90 group.rename and group.setColor edit the group of the active tab", () => {
  const { useStore } = store;
  open(1);
  useStore.getState().groupTab(1);
  const id = useStore.getState().groups[0]!.id;
  store.run("group.rename");
  expect(useStore.getState().groupEdit).toEqual({ mode: "rename", tab: 1 });
  useStore.getState().rename(id, "Read");
  store.run("group.setColor");
  expect(useStore.getState().groupEdit).toEqual({ mode: "color", tab: 1 });
  useStore.getState().recolor(id, "#6aa84f");
  expect(useStore.getState().groups[0]).toMatchObject({ name: "Read", color: "#6aa84f" });
});

test("REQ-CFG-80 a new group is named in the active language", () => {
  const { useStore } = store;
  open(1);
  useStore.setState({ locale: "de" });
  useStore.getState().groupTab(1);
  expect(useStore.getState().groups[0]!.name).toBe("Gruppe 1");
});

test("REQ-TAB-110 tab.moveToGroup opens the move dialog and group commands need a group", () => {
  const { useStore } = store;
  open(1);
  store.run("group.rename");
  expect(useStore.getState().groupEdit).toBeNull();
  store.run("tab.moveToGroup");
  expect(useStore.getState().groupEdit).toEqual({ mode: "move", tab: 1 });
});

test("REQ-SYN-50 inverse at cursor searches the last pointer position on the active document", () => {
  open(1);
  ipc.synctexInverse.mockReset().mockResolvedValue(undefined);
  store.setCursor(2, 2, 30, 40);
  store.run("synctex.inverseAtCursor");
  expect(ipc.synctexInverse).not.toHaveBeenCalled();
  store.setCursor(1, 2, 30, 40);
  store.run("synctex.inverseAtCursor");
  expect(ipc.synctexInverse).toHaveBeenCalledWith(1, 2, 30, 40);
});

test("REQ-SYN-60 synctex.setEditor opens the settings with the editor command focused", () => {
  store.run("synctex.setEditor");
  expect(store.useStore.getState()).toMatchObject({ settingsOpen: true, settingsFocus: "synctex" });
});

const placeholders = (pending: number, missing: number) => {
  store.useStore.setState({
    tabs: [{ id: 1, title: "a.pdf" }, { id: pending, title: "b.pdf" }, { id: missing, title: "c.pdf" }],
    active: 1,
    placeholders: { [pending]: { path: "/b.pdf", missing: false }, [missing]: { path: "/c.pdf", missing: true } },
  });
};

test("REQ-TAB-180 a pending tab loads on first activation only", () => {
  placeholders(2, 3);
  store.useStore.getState().activate(2);
  store.useStore.getState().activate(1);
  store.useStore.getState().activate(2);
  expect(ipc.tabLoad).toHaveBeenCalledTimes(1);
  expect(ipc.tabLoad).toHaveBeenCalledWith(2);
});

test("REQ-TAB-180 an opened document replaces the pending tab without a second tab", () => {
  placeholders(2, 3);
  open(2);
  const s = store.useStore.getState();
  expect(s.tabs.filter((t) => t.id === 2)).toHaveLength(1);
  expect(s.placeholders[2]).toBeUndefined();
  expect(s.docs[2]).toBeDefined();
});

test("REQ-TAB-170 a missing file keeps its tab and does not load", () => {
  placeholders(2, 3);
  store.useStore.getState().activate(3);
  expect(ipc.tabLoad).not.toHaveBeenCalled();
  expect(store.useStore.getState().placeholders[3]).toMatchObject({ path: "/c.pdf", missing: true });
});

test("REQ-TAB-170 a failed lazy load turns the tab into a missing placeholder", async () => {
  placeholders(2, 3);
  ipc.tabLoad.mockRejectedValue(new Error("gone"));
  store.useStore.getState().activate(2);
  await vi.waitFor(() => expect(store.useStore.getState().placeholders[2]).toMatchObject({ missing: true, loading: false }));
});

test("REQ-TAB-170 relocate clears the placeholder and a cancelled dialog keeps it", async () => {
  placeholders(2, 3);
  ipc.tabRelocate.mockResolvedValueOnce(false);
  store.useStore.getState().relocate(3);
  await Promise.resolve();
  expect(store.useStore.getState().placeholders[3]).toBeDefined();
  store.useStore.getState().relocate(3);
  await vi.waitFor(() => expect(store.useStore.getState().placeholders[3]).toBeUndefined());
});

test("REQ-TAB-170 closing a placeholder tab removes it", async () => {
  placeholders(2, 3);
  expect(await store.closeDoc(3)).toBe(true);
  const s = store.useStore.getState();
  expect(s.tabs.map((t) => t.id)).toEqual([1, 2]);
  expect(s.placeholders[3]).toBeUndefined();
});

const reloadTo = (pages: number) =>
  store.useStore.getState().upsert({ id: 1, rev: 1, title: "d1", pages: Array.from({ length: pages }, () => ({ width: 600, height: 800 })) }, false);

test("REQ-LIV-60 reload with fewer pages shows the last page and keeps the zoom", () => {
  open(1, 10);
  store.useStore.setState({ current: 8, zoom: 2 });
  reloadTo(4);
  expect(store.useStore.getState()).toMatchObject({ current: 3, zoom: 2 });
});

test("REQ-LIV-50 reload keeps the page, zoom and view mode", () => {
  open(1, 10);
  store.useStore.setState({ current: 4, zoom: 2, mode: "single" });
  reloadTo(12);
  expect(store.useStore.getState()).toMatchObject({ current: 4, zoom: 2, mode: "single" });
});

test("REQ-LIV-50 reload keeps the scroll offset of the document", () => {
  open(1, 10);
  store.useStore.getState().setScroll(1, 480);
  reloadTo(12);
  expect(store.useStore.getState().scroll[1]).toBe(480);
});

test("REQ-LIV-60 reload with enough pages keeps the current page", () => {
  open(1, 10);
  store.useStore.setState({ current: 8 });
  reloadTo(12);
  expect(store.useStore.getState().current).toBe(8);
});

test("REQ-CFG-30 view.invertPages toggles the dark page rendering", () => {
  store.useStore.setState({ invertPages: false });
  store.run("view.invertPages");
  expect(store.useStore.getState().invertPages).toBe(true);
  store.run("view.invertPages");
  expect(store.useStore.getState().invertPages).toBe(false);
});

test("REQ-LIV-100 reload from disk clears the conflict and keep my edits clears it without a reload", async () => {
  ipc.docReloadDisk.mockResolvedValue(undefined);
  store.useStore.setState({ conflict: { 1: true, 2: true } });
  await store.reloadFromDisk(1);
  expect(ipc.docReloadDisk).toHaveBeenCalledWith(1);
  expect(store.useStore.getState().conflict).toEqual({ 2: true });
  store.keepEdits(2);
  expect(store.useStore.getState().conflict).toEqual({});
  expect(ipc.docReloadDisk).toHaveBeenCalledTimes(1);
});

test("REQ-LIV-110 liveReload switches the active document off and on and keeps the state if the backend fails", async () => {
  ipc.docLiveSet.mockReset().mockResolvedValue(undefined);
  open(1);
  store.run("liveReload");
  await vi.waitFor(() => expect(store.useStore.getState().liveOff).toEqual({ 1: true }));
  expect(ipc.docLiveSet).toHaveBeenLastCalledWith(1, false);
  store.run("liveReload");
  await vi.waitFor(() => expect(store.useStore.getState().liveOff).toEqual({}));
  expect(ipc.docLiveSet).toHaveBeenLastCalledWith(1, true);
  ipc.docLiveSet.mockRejectedValueOnce(new Error("x"));
  store.run("liveReload");
  await Promise.resolve();
  await Promise.resolve();
  expect(store.useStore.getState().liveOff).toEqual({});
});

test("REQ-VIW-310 copy puts the selected text on the clipboard", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  vi.stubGlobal("navigator", { language: "en", clipboard: { writeText } });
  store.useStore.setState({ textSel: null });
  store.run("copy");
  await Promise.resolve();
  expect(writeText).not.toHaveBeenCalled();
  store.useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 4 } } });
  store.run("copy");
  await vi.waitFor(() => expect(writeText).toHaveBeenCalledWith("alpha beta"));
});

test("REQ-TAB-130 detaching a tab removes it from this window and keeps the document open", async () => {
  const { useStore, detachTab } = store;
  open(1);
  open(2);
  expect(await detachTab(1)).toBe(true);
  expect(ipc.tabDetach).toHaveBeenCalledWith(1);
  expect(useStore.getState().tabs.map((t) => t.id)).toEqual([2]);
  expect(ipc.docClose).not.toHaveBeenCalled();
});

test("REQ-TAB-130 a failed detach keeps the tab in this window", async () => {
  const { useStore, detachTab } = store;
  open(1);
  ipc.tabDetach.mockRejectedValueOnce(new Error("window"));
  expect(await detachTab(1)).toBe(false);
  expect(useStore.getState().tabs.map((t) => t.id)).toEqual([1]);
});

test("REQ-TAB-140 moving a tab to the main window hands over its id and keeps the document open", async () => {
  const { useStore, moveTabToMain } = store;
  open(1);
  expect(await moveTabToMain(1)).toBe(true);
  expect(ipc.tabMove).toHaveBeenCalledWith(1);
  expect(ipc.docClose).not.toHaveBeenCalled();
});

test("REQ-TAB-140 a failed move leaves the tab in this window", async () => {
  const { useStore, moveTabToMain } = store;
  open(1);
  ipc.tabMove.mockRejectedValueOnce(new Error("window"));
  expect(await moveTabToMain(1)).toBe(false);
  expect(useStore.getState().tabs.map((t) => t.id)).toEqual([1]);
});

test("REQ-TAB-30 activating an id that is not a tab of this window changes nothing", () => {
  const { useStore } = store;
  open(1);
  useStore.getState().activate(9);
  expect(useStore.getState()).toMatchObject({ active: 1 });
});

test("REQ-VIW-250 a link jump puts the destination's position at the top of the view", () => {
  const { useStore } = store;
  open(1);
  useStore.setState({ zoom: 2 });
  const main = { scrollTop: 1000, getBoundingClientRect: () => ({ top: 50 }) };
  const page = { scrollIntoView: vi.fn(), getBoundingClientRect: () => ({ top: 60 }), closest: () => main };
  const before = document;
  vi.stubGlobal("document", { ...before, getElementById: (id: string) => (id === "page-3" ? page : null) });
  vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => (cb(0), 0));
  try {
    useStore.getState().jumpTo(3);
    expect(main.scrollTop).toBe(1000);
    useStore.getState().jumpTo(3, 100);
    expect(page.scrollIntoView).toHaveBeenCalledWith({ block: "start" });
    expect(main.scrollTop).toBe(1000 + 10 + 100 * 2);
    expect(useStore.getState().current).toBe(3);
  } finally {
    vi.stubGlobal("document", before);
  }
});

test("close(id) cleans up all per-doc maps and notifies registered close hooks", () => {
  const { useStore, registerDocCloseHook } = store;
  open(1);
  open(2);
  useStore.setState({
    stale: { 1: true, 2: true },
    dirty: { 1: true, 2: true },
    conflict: { 1: true },
    liveOff: { 1: true },
    views: { 1: { page: 2, zoom: 1.5 }, 2: { page: 1, zoom: 1 } },
    reloaded: { 1: true },
    signed: { 1: true },
    scroll: { 1: 120 },
  });
  const closed: number[] = [];
  const off = registerDocCloseHook((id) => closed.push(id));
  useStore.getState().close(1);
  off();
  const s = useStore.getState();
  expect(closed).toEqual([1]);
  expect(s.docs[1]).toBeUndefined();
  expect(s.stale[1]).toBeUndefined();
  expect(s.dirty[1]).toBeUndefined();
  expect(s.conflict[1]).toBeUndefined();
  expect(s.liveOff[1]).toBeUndefined();
  expect(s.views[1]).toBeUndefined();
  expect(s.reloaded[1]).toBeUndefined();
  expect(s.signed[1]).toBeUndefined();
  expect(s.scroll[1]).toBeUndefined();
  expect(s.stale[2]).toBe(true);
  expect(s.dirty[2]).toBe(true);
});

test("setRibbonHidden updates state cleanly", () => {
  store.useStore.getState().setRibbonHidden(true);
  expect(store.useStore.getState().ribbonHidden).toBe(true);
  store.useStore.getState().setRibbonHidden(false);
  expect(store.useStore.getState().ribbonHidden).toBe(false);
});
