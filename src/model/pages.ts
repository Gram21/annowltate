export type Pick = { pages: number[]; anchor: number };

export const emptyPick: Pick = { pages: [], anchor: 0 };

// REQ-PGE-10
export function pick(s: Pick, page: number, mods: { toggle: boolean; range: boolean }): Pick {
  if (mods.range) {
    const [a, b] = [Math.min(s.anchor, page), Math.max(s.anchor, page)];
    return { pages: Array.from({ length: b - a + 1 }, (_, i) => a + i), anchor: s.anchor };
  }
  if (mods.toggle) {
    const has = s.pages.includes(page);
    return { pages: has ? s.pages.filter((p) => p !== page) : [...s.pages, page].sort((x, y) => x - y), anchor: page };
  }
  return { pages: [page], anchor: page };
}

export const target = (picked: number[], current: number) => (picked.length ? picked : [current]);

/** Slot among the pages that stay, for a drop before page `before`. */
export const dropSlot = (moving: number[], before: number) => Array.from({ length: before }, (_, i) => i).filter((p) => !moving.includes(p)).length;

/** Slot among the pages that stay when the moved pages shall start at 1-based `position`. */
export const moveSlot = (count: number, moving: number, position: number) => Math.max(0, Math.min(position - 1, count - moving));

/** One part for each block of `n` pages. */
export const splitEvery = (count: number, n: number): number[][] =>
  Array.from({ length: Math.ceil(count / n) }, (_, i) => Array.from({ length: Math.min(n, count - i * n) }, (_, k) => i * n + k));

/** Each selected page starts a new part. Without a selection every page is a part. */
export function splitGroups(count: number, starts: number[]): number[][] {
  const cuts = starts.length ? [...new Set([0, ...starts])].sort((a, b) => a - b) : Array.from({ length: count }, (_, i) => i);
  return cuts.map((c, i) => Array.from({ length: (cuts[i + 1] ?? count) - c }, (_, k) => c + k));
}
