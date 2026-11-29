import { beforeAll, beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ docUnlock: vi.fn() }));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

type Store = typeof import("./store");
let store: Store;

beforeAll(async () => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
  store = await import("./store");
});

beforeEach(() => {
  ipc.docUnlock.mockReset();
  store.useStore.setState({ unlock: { doc: 3, name: "a.pdf", wrong: false } });
});

test("REQ-VIW-70 a wrong password keeps the prompt open and marks it as wrong", async () => {
  ipc.docUnlock.mockRejectedValue({ code: "pdf.password_required", detail: "PasswordRequired" });
  await store.unlockDoc(3, "nope");
  expect(ipc.docUnlock).toHaveBeenCalledWith(3, "nope");
  expect(store.useStore.getState().unlock).toEqual({ doc: 3, name: "a.pdf", wrong: true });
});

test("REQ-VIW-70 a correct password closes the prompt", async () => {
  ipc.docUnlock.mockResolvedValue(undefined);
  await store.unlockDoc(3, "annowltate");
  expect(store.useStore.getState().unlock).toBeNull();
});

test("REQ-VIW-80 an open failure other than a password error closes the prompt", async () => {
  ipc.docUnlock.mockRejectedValue({ code: "doc.unknown", detail: "UnknownDoc" });
  await store.unlockDoc(3, "annowltate");
  expect(store.useStore.getState().unlock).toBeNull();
});
