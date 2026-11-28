export type ViewMode = "continuous" | "single" | "spread" | "grid";

const order: ViewMode[] = ["continuous", "single", "spread", "grid"];

export const nextMode = (m: ViewMode): ViewMode => order[(order.indexOf(m) + 1) % order.length]!;

export const clampPage = (page: number, count: number) => Math.max(0, Math.min(page, count - 1));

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
