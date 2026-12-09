export type Hit = { page: number; rects: [number, number, number, number][] };

// REQ-VIW-330
export function wrapIndex(i: number, n: number, d: 1 | -1): number {
  return n === 0 ? -1 : (((i + d) % n) + n) % n;
}

// REQ-VIW-320
export function firstFrom(hits: Hit[], page: number): number {
  const i = hits.findIndex((h) => h.page >= page);
  return hits.length === 0 ? -1 : i === -1 ? 0 : i;
}
