import type { OutlineItem } from "./doc";

type Hit = { path: number[]; at: number } | null;

const pick = (best: Hit, items: OutlineItem[], page: number, prefix: number[]): Hit =>
  items.reduce<Hit>((acc, it, i) => {
    const path = [...prefix, i];
    const own = it.page !== null && it.page <= page && (acc === null || it.page >= acc.at) ? { path, at: it.page } : acc;
    return pick(own, it.children, page, path);
  }, best);

/** Index path of the entry that owns `page`: the greatest destination at or before it. Later entries win ties. */
export const currentOutlinePath = (items: OutlineItem[], page: number): number[] | null => pick(null, items, page, [])?.path ?? null;

export const samePath = (a: number[] | null, b: number[]) => a !== null && a.length === b.length && a.every((v, i) => v === b[i]);
