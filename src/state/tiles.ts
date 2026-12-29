import { fetchPage, fetchTile } from "../platform/ipc";
import { registerDocCloseHook } from "./helpers";

const TILE_SLOTS = 2;
const TILE_CACHE_MAX_BYTES = 64 * 1024 * 1024;
export const FULL_PAGE_MAX_PIXELS = 8_000_000;

export const TILE_PRIORITY = {
  thumbnail: 1,
  preload: 2,
  visible: 3,
  backdrop: 4,
} as const;

type CachedTile = { doc: number; img: ImageData; bytes: number };

const tileCache = new Map<string, CachedTile>();
let tileCacheBytes = 0;

function tileKey(doc: number, rev: number, page: number, scale: number, x: number, y: number, annotations: boolean): string {
  return `${doc}:${rev}:${page}:${scale}:${x}:${y}:${annotations ? 1 : 0}`;
}

function pageKey(doc: number, rev: number, page: number, scale: number, annotations: boolean): string {
  return `P:${doc}:${rev}:${page}:${scale}:${annotations ? 1 : 0}`;
}

function getCachedByKey(key: string): ImageData | null {
  const hit = tileCache.get(key);
  if (!hit) return null;
  tileCache.delete(key);
  tileCache.set(key, hit);
  return hit.img;
}

export function getCachedTile(
  doc: number,
  rev: number,
  page: number,
  scale: number,
  x: number,
  y: number,
  annotations = true,
): ImageData | null {
  return getCachedByKey(tileKey(doc, rev, page, scale, x, y, annotations));
}

export function getCachedPage(doc: number, rev: number, page: number, scale: number, annotations = true): ImageData | null {
  return getCachedByKey(pageKey(doc, rev, page, scale, annotations));
}

function putCachedTile(key: string, doc: number, img: ImageData): void {
  const bytes = img.data?.byteLength ?? 0;
  if (bytes <= 0 || bytes > TILE_CACHE_MAX_BYTES) return;
  const old = tileCache.get(key);
  if (old) {
    tileCacheBytes -= old.bytes;
    tileCache.delete(key);
  }
  while (tileCacheBytes + bytes > TILE_CACHE_MAX_BYTES) {
    const oldestKey = tileCache.keys().next().value;
    if (oldestKey === undefined) break;
    const oldest = tileCache.get(oldestKey)!;
    tileCacheBytes -= oldest.bytes;
    tileCache.delete(oldestKey);
  }
  tileCache.set(key, { doc, img, bytes });
  tileCacheBytes += bytes;
}

export function clearDocTiles(doc: number): void {
  for (const [key, entry] of tileCache) {
    if (entry.doc === doc) {
      tileCacheBytes -= entry.bytes;
      tileCache.delete(key);
    }
  }
}

registerDocCloseHook(clearDocTiles);

type QueuedTile = {
  live: () => boolean;
  priority: () => number;
  start: () => void;
  cancel: () => void;
};

let tilesBusy = 0;
const tilesWaiting: QueuedTile[] = [];
const inflight = new Map<string, Promise<ImageData | null>>();

function pruneDead() {
  for (let i = tilesWaiting.length - 1; i >= 0; i--) {
    const entry = tilesWaiting[i]!;
    if (!entry.live()) {
      tilesWaiting.splice(i, 1);
      entry.cancel();
    }
  }
}

function pickNext(): QueuedTile | undefined {
  let bestIdx = -1;
  let bestPri = -Infinity;
  for (let i = tilesWaiting.length - 1; i >= 0; i--) {
    const entry = tilesWaiting[i]!;
    if (!entry.live()) {
      tilesWaiting.splice(i, 1);
      entry.cancel();
      if (bestIdx > i) bestIdx--;
      continue;
    }
    const pri = entry.priority();
    if (pri > bestPri) {
      bestPri = pri;
      bestIdx = i;
    }
  }
  return bestIdx >= 0 ? tilesWaiting.splice(bestIdx, 1)[0] : undefined;
}

function nextTile() {
  while (tilesBusy < TILE_SLOTS && tilesWaiting.length) {
    const entry = pickNext();
    if (!entry) break;
    entry.start();
  }
}

function scheduleFetch(
  key: string,
  doc: number,
  run: () => Promise<ImageData | null>,
  live: () => boolean,
  priority: number | (() => number),
): Promise<ImageData | null> {
  pruneDead();
  if (!live()) return Promise.resolve(null);
  const cached = getCachedByKey(key);
  if (cached) return Promise.resolve(cached);
  const shared = inflight.get(key);
  if (shared) return shared.then((img) => (live() ? img : null));
  const priFn = typeof priority === "function" ? priority : () => priority;
  return new Promise((resolve) => {
    tilesWaiting.push({
      live,
      priority: priFn,
      cancel: () => resolve(null),
      start: () => {
        const hit = getCachedByKey(key);
        if (hit) {
          resolve(hit);
          return;
        }
        const running = inflight.get(key);
        if (running) {
          void running.then((img) => resolve(live() ? img : null));
          return;
        }
        tilesBusy++;
        const p = run()
          .catch(() => null)
          .then((img) => {
            inflight.delete(key);
            if (img) putCachedTile(key, doc, img);
            tilesBusy--;
            nextTile();
            return img;
          });
        inflight.set(key, p);
        void p.then((img) => resolve(live() ? img : null));
      },
    });
    nextTile();
  });
}

// REQ-NFR-30: the engine renders one tile at a time, so highest-priority newest requests go first and dead ones never reach it.
export function loadTile(
  doc: number,
  rev: number,
  page: number,
  scale: number,
  x: number,
  y: number,
  annotations = true,
  live: () => boolean = () => true,
  priority: number | (() => number) = TILE_PRIORITY.preload,
): Promise<ImageData | null> {
  return scheduleFetch(
    tileKey(doc, rev, page, scale, x, y, annotations),
    doc,
    () => fetchTile(doc, rev, page, scale, x, y, annotations),
    live,
    priority,
  );
}

// REQ-NFR-30: fetches a whole page in one IPC round-trip so all tiles of that page paint from a shared bitmap.
export function loadPage(
  doc: number,
  rev: number,
  page: number,
  scale: number,
  annotations = true,
  live: () => boolean = () => true,
  priority: number | (() => number) = TILE_PRIORITY.preload,
): Promise<ImageData | null> {
  return scheduleFetch(
    pageKey(doc, rev, page, scale, annotations),
    doc,
    () => fetchPage(doc, rev, page, scale, annotations),
    live,
    priority,
  );
}
