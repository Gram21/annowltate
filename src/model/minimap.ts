export const MINIMAP_WIDTH = 100;
export const MINIMAP_MAX_HEIGHT = 170;
export const MINIMAP_VIEW_SHARE = 0.25;
export const MINIMAP_MIN_VIEW = 240;
export const MINIMAP_MARKER = 0.4;
export const MINIMAP_INSET = 12;

const VIEW_PAD = 16;
const PAGE_GAP = 12;

type View = { scrollTop: number; clientHeight: number };
export type Viewport = View & { scrollLeft: number; clientWidth: number; pageLeft: number; pageWidth: number };

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));
const scrollAfter = (pos: number, delta: number, total: number, shown: number) => clamp(pos + delta, 0, Math.max(0, total - shown));

export function minimapHeight(viewHeight: number): number {
  if (viewHeight < MINIMAP_MIN_VIEW) return 0;
  return Math.min(MINIMAP_MAX_HEIGHT, MINIMAP_VIEW_SHARE * viewHeight);
}

export function minimapScale(refWidthPx: number): number {
  return MINIMAP_WIDTH / refWidthPx;
}

export function minimapPageX(pageWidth: number, miniZoom: number): number {
  return (MINIMAP_WIDTH - pageWidth * miniZoom) / 2;
}

export function pageTops(heights: number[]): number[] {
  const tops: number[] = [];
  let y = VIEW_PAD;
  for (const h of heights) {
    tops.push(y);
    y += h + PAGE_GAP;
  }
  return tops;
}

export function readingLine(view: View): number {
  return view.scrollTop + MINIMAP_MARKER * view.clientHeight;
}

export function stripOffset(view: View, scale: number, markerY: number): number {
  return markerY - readingLine(view) * scale;
}

export function viewportBox(view: Viewport, scale: number, markerY: number): { top: number; height: number; left: number; width: number } {
  const height = view.clientHeight * scale;
  const start = clamp(view.scrollLeft - view.pageLeft, 0, view.pageWidth);
  const end = clamp(view.scrollLeft + view.clientWidth - view.pageLeft, 0, view.pageWidth);
  return { top: markerY - MINIMAP_MARKER * height, height, left: start * scale, width: (end - start) * scale };
}

export function visibleSpan(view: View, scale: number, markerY: number, height: number): { top: number; bottom: number } {
  const top = readingLine(view) - markerY / scale;
  return { top, bottom: top + height / scale };
}

export function pagesIn(tops: number[], heights: number[], span: { top: number; bottom: number }): [number, number] {
  const hits = tops.flatMap((t, i) => (t < span.bottom && t + heights[i]! > span.top ? [i] : []));
  return hits.length ? [hits[0]!, hits[hits.length - 1]!] : [0, -1];
}

export function scrollTopAfter(view: View & { scrollHeight: number }, delta: number): number {
  return scrollAfter(view.scrollTop, delta, view.scrollHeight, view.clientHeight);
}

export function scrollLeftAfter(view: { scrollLeft: number; clientWidth: number; scrollWidth: number }, delta: number): number {
  return scrollAfter(view.scrollLeft, delta, view.scrollWidth, view.clientWidth);
}
