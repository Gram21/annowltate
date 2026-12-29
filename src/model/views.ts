export type ViewMode = "continuous" | "single" | "spread" | "grid";

export const viewModes: ViewMode[] = ["continuous", "single", "spread", "grid"];
const order = viewModes;

export const nextMode = (m: ViewMode): ViewMode => order[(order.indexOf(m) + 1) % order.length]!;

export const clampPage = (page: number, count: number) => Math.max(0, Math.min(page, count - 1));

// REQ-VIW-150, REQ-VIW-160, REQ-VIW-180
/** Rows of page indexes shown for a mode. Single shows only the current page. */
export function rows(mode: ViewMode, count: number, current: number, cover: boolean): number[][] {
  const all = Array.from({ length: count }, (_, i) => i);
  switch (mode) {
    case "single":
      return count ? [[clampPage(current, count)]] : [];
    case "grid":
      return [all];
    case "spread": {
      const out: number[][] = [];
      let i = 0;
      if (cover && count) out.push([i++]);
      for (; i < count; i += 2) out.push(i + 1 < count ? [i, i + 1] : [i]);
      return out;
    }
    default:
      return all.map((i) => [i]);
  }
}

// REQ-VIW-170, REQ-VIW-175
/** Page and edge to show after a wheel step at the edge of the single page, or undefined. */
export function edgeStep(deltaY: number, atTop: boolean, atBottom: boolean, current: number, count: number): { page: number; edge: "top" | "bottom" } | undefined {
  if (deltaY > 0 && atBottom && current < count - 1) return { page: current + 1, edge: "top" };
  if (deltaY < 0 && atTop && current > 0) return { page: current - 1, edge: "bottom" };
  return undefined;
}

/** Index of the last page whose top offset is at or above `viewTop` (0 when empty or above page 0). */
export function pageAtScrollBy(count: number, topOf: (index: number) => number, viewTop: number): number {
  if (count <= 0) return 0;
  let lo = 0;
  let hi = count - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (topOf(mid) <= viewTop) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}

/** Index of the last page whose top offset is at or above `viewTop` (0 when empty or above page 0). */
export function pageAtScroll(tops: readonly number[], viewTop: number): number {
  return pageAtScrollBy(tops.length, (i) => tops[i]!, viewTop);
}
