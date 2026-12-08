import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ windowClose: vi.fn(), docClose: vi.fn() }));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

type Store = typeof import("./store");
let store: Store;

beforeAll(async () => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
  store = await import("./store");
});

beforeEach(() => {
  ipc.windowClose.mockReset();
  ipc.docClose.mockReset();
});

test("REQ-TAB-40 tab.close with no open tab closes the window", () => {
  store.useStore.setState({ tabs: [], active: null });
  store.run("tab.close");
  expect(ipc.windowClose).toHaveBeenCalledTimes(1);
});

test("REQ-TAB-40 tab.close with a pinned active tab keeps the window open", () => {
  store.useStore.setState({ tabs: [{ id: 1, name: "a.pdf", pinned: true } as never], active: 1 });
  store.run("tab.close");
  expect(ipc.windowClose).not.toHaveBeenCalled();
});
