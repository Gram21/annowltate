import { expect, test, vi } from "vitest";

const pending: { args: unknown[]; resolve: (v: null) => void }[] = [];
const ipc = vi.hoisted(() => ({ fetchTile: vi.fn(), fetchPage: vi.fn() }));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { clearDocTiles, getCachedPage, getCachedTile, loadPage, loadTile, TILE_PRIORITY } from "./store";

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

test("REQ-NFR-30 higher-priority visible tiles preempt thumbnails and preload tiles", async () => {
  const queue: { args: unknown[]; resolve: (v: null) => void }[] = [];
  ipc.fetchTile.mockReset();
  ipc.fetchTile.mockImplementation((...args: unknown[]) => new Promise((resolve) => queue.push({ args, resolve })));
  let promoted: number = TILE_PRIORITY.preload;
  const jobs = [
    loadTile(2, 0, 0, 2, 0, 0, true, () => true, TILE_PRIORITY.preload),
    loadTile(2, 0, 0, 2, 0, 1, true, () => true, TILE_PRIORITY.preload),
    loadTile(2, 0, 0, 2, 0, 2, true, () => true, TILE_PRIORITY.thumbnail),
    loadTile(2, 0, 0, 2, 0, 3, true, () => true, () => promoted),
    loadTile(2, 0, 0, 2, 0, 4, true, () => true, TILE_PRIORITY.thumbnail),
  ];
  ipc.fetchTile.mockClear();
  // Promote tile 3 to visible after thumbnails were queued after it.
  promoted = TILE_PRIORITY.visible;
  while (queue.length) {
    queue.shift()!.resolve(null);
    await flush();
  }
  await Promise.all(jobs);
  expect(ipc.fetchTile.mock.calls.map((c) => c[5])).toEqual([3, 4, 2]);
});

test("REQ-NFR-30 caches fetched tiles, deduplicates in-flight requests, and clears on doc close", async () => {
  const img = { width: 4, height: 4, data: new Uint8ClampedArray(64) } as unknown as ImageData;
  let resolveFetch!: (v: ImageData) => void;
  ipc.fetchTile.mockReset();
  ipc.fetchTile.mockImplementation(() => new Promise((resolve) => { resolveFetch = resolve; }));

  const a = loadTile(9, 1, 0, 2, 0, 0);
  const b = loadTile(9, 1, 0, 2, 0, 0);
  expect(ipc.fetchTile).toHaveBeenCalledTimes(1);
  resolveFetch(img);
  expect(await a).toBe(img);
  expect(await b).toBe(img);
  expect(getCachedTile(9, 1, 0, 2, 0, 0)).toBe(img);

  // Subsequent load serves directly from cache without calling fetchTile again.
  expect(await loadTile(9, 1, 0, 2, 0, 0)).toBe(img);
  expect(ipc.fetchTile).toHaveBeenCalledTimes(1);

  clearDocTiles(9);
  expect(getCachedTile(9, 1, 0, 2, 0, 0)).toBeNull();
});

test("REQ-NFR-30 loadPage shares one whole-page fetch across all tiles on the page", async () => {
  const img = { width: 1024, height: 1024, data: new Uint8ClampedArray(1024 * 1024 * 4) } as unknown as ImageData;
  let resolveFetch!: (v: ImageData) => void;
  ipc.fetchPage.mockReset();
  ipc.fetchPage.mockImplementation(() => new Promise((resolve) => { resolveFetch = resolve; }));

  const a = loadPage(11, 0, 3, 2);
  const b = loadPage(11, 0, 3, 2);
  expect(ipc.fetchPage).toHaveBeenCalledTimes(1);
  resolveFetch(img);
  expect(await a).toBe(img);
  expect(await b).toBe(img);
  expect(getCachedPage(11, 0, 3, 2)).toBe(img);
  clearDocTiles(11);
  expect(getCachedPage(11, 0, 3, 2)).toBeNull();
});
