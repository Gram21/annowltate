import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const display = vi.hoisted(() => ({
  isFullscreen: vi.fn(() => Promise.resolve(false)),
  setFullscreen: vi.fn((_on: boolean) => Promise.resolve()),
  keepDisplayAwake: vi.fn((_on: boolean) => Promise.resolve()),
}));
vi.mock("../platform/display", () => display);

type Store = typeof import("./store");
let store: Store;
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeAll(async () => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
  store = await import("./store");
});

beforeEach(() => {
  Object.values(display).forEach((f) => f.mockClear());
  display.isFullscreen.mockImplementation(() => Promise.resolve(false));
  const pages = Array.from({ length: 5 }, () => ({ width: 612, height: 792 }));
  store.useStore.setState({ active: 1, docs: { 1: { id: 1, pages } } as never, mode: "grid", returnMode: "spread", zoom: 1.5, current: 3, presentation: null });
});

test("REQ-VIW-212 entering shows single pages and leaving restores mode, zoom, page and window state", async () => {
  display.isFullscreen.mockImplementation(() => Promise.resolve(true));
  await store.enterPresentation();
  const during = store.useStore.getState();
  expect(during.presentation).toEqual({ doc: 1, mode: "grid", returnMode: "spread", zoom: 1.5, current: 3, fullscreen: true });
  expect(during.mode).toBe("single");
  expect(display.setFullscreen).toHaveBeenLastCalledWith(true);
  expect(display.keepDisplayAwake).toHaveBeenLastCalledWith(true);

  store.useStore.setState({ zoom: 3, current: 0, mode: "single" });
  await store.leavePresentation();
  await flush();
  const after = store.useStore.getState();
  expect(after.presentation).toBeNull();
  expect(after.mode).toBe("grid");
  expect(after.returnMode).toBe("spread");
  expect(after.zoom).toBe(1.5);
  expect(after.current).toBe(3);
  expect(display.setFullscreen).toHaveBeenLastCalledWith(true);
  expect(display.keepDisplayAwake).toHaveBeenLastCalledWith(false);
});

test("REQ-VIW-212 leaving restores a window that was not full screen", async () => {
  await store.enterPresentation();
  expect(store.useStore.getState().presentation?.fullscreen).toBe(false);
  await store.leavePresentation();
  expect(display.setFullscreen).toHaveBeenLastCalledWith(false);
});

test("REQ-VIW-212 the command toggles presentation mode and a second entry is ignored", async () => {
  await store.enterPresentation();
  await store.enterPresentation();
  expect(display.setFullscreen.mock.calls.filter(([on]) => on)).toHaveLength(1);
  await store.leavePresentation();
  expect(store.useStore.getState().presentation).toBeNull();
});
