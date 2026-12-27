import { fetchTile } from "../platform/ipc";

const TILE_SLOTS = 2;

type QueuedTile = {
  live: () => boolean;
  start: () => void;
  cancel: () => void;
};

let tilesBusy = 0;
const tilesWaiting: QueuedTile[] = [];

function pruneDead() {
  for (let i = tilesWaiting.length - 1; i >= 0; i--) {
    const entry = tilesWaiting[i]!;
    if (!entry.live()) {
      tilesWaiting.splice(i, 1);
      entry.cancel();
    }
  }
}

function nextTile() {
  while (tilesBusy < TILE_SLOTS && tilesWaiting.length) {
    const entry = tilesWaiting.pop()!;
    if (!entry.live()) {
      entry.cancel();
      continue;
    }
    entry.start();
  }
}

// REQ-NFR-30: the engine renders one tile at a time, so newest requests go first and dead ones never reach it.
export function loadTile(
  doc: number,
  rev: number,
  page: number,
  scale: number,
  x: number,
  y: number,
  annotations = true,
  live: () => boolean = () => true,
): Promise<ImageData | null> {
  pruneDead();
  if (!live()) return Promise.resolve(null);
  return new Promise((resolve) => {
    tilesWaiting.push({
      live,
      cancel: () => resolve(null),
      start: () => {
        tilesBusy++;
        fetchTile(doc, rev, page, scale, x, y, annotations)
          .catch(() => null)
          .then((img) => {
            tilesBusy--;
            resolve(img);
            nextTile();
          });
      },
    });
    nextTile();
  });
}
