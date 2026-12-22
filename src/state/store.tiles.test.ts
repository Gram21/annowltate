import { expect, test, vi } from "vitest";

const pending: { args: unknown[]; resolve: (v: null) => void }[] = [];
const ipc = vi.hoisted(() => ({ fetchTile: vi.fn() }));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { loadTile } from "./store";

const flush = () => new Promise((r) => setTimeout(r, 0));

test("REQ-NFR-30 tiles load newest first, two at a time, and skip requests that died while waiting", async () => {
  ipc.fetchTile.mockImplementation((...args: unknown[]) => new Promise((resolve) => pending.push({ args, resolve })));
  let fiveLive = true;
  const done = [0, 1, 2, 3, 4, 5].map((y) => loadTile(1, 0, 0, 2, 0, y, true, () => y !== 5 || fiveLive));
  ipc.fetchTile.mockClear();
  expect(pending.map((p) => p.args[5])).toEqual([0, 1]);
  fiveLive = false;
  pending.shift()!.resolve(null);
  await flush();
  expect(pending.map((p) => p.args[5])).toEqual([1, 4]);
  expect(await done[5]).toBeNull();
  ipc.fetchTile.mockRejectedValueOnce(new Error("offline"));
  pending.shift()!.resolve(null);
  await flush();
  expect(await done[3]).toBeNull();
  while (pending.length) {
    pending.shift()!.resolve(null);
    await flush();
  }
  await Promise.all(done);
  expect(ipc.fetchTile.mock.calls.map((c) => c[5])).toEqual([4, 3, 2]);
});
