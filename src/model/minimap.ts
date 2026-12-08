export const MINIMAP_WIDTH = 130;
export const MINIMAP_MARKER = 0.4;
export const MINIMAP_INSET = 12;

const VIEW_PAD = 16;
const PAGE_GAP = 12;

type View = { scrollTop: number; clientHeight: number };

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

export function minimapHeight(viewHeight: number, aspect: number): number {
  const avail = Math.max(0, viewHeight - 2 * MINIMAP_INSET);
  return Math.max(Math.min(0.7 * viewHeight, avail), Math.min(MINIMAP_WIDTH * aspect, avail));
}

export function minimapScale(refWidthPx: number): number {
  return MINIMAP_WIDTH / refWidthPx;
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

export function viewportBox(view: View, scale: number, markerY: number): { top: number; height: number } {
  const height = view.clientHeight * scale;
  return { top: markerY - MINIMAP_MARKER * height, height };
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
  return clamp(view.scrollTop + delta, 0, Math.max(0, view.scrollHeight - view.clientHeight));
}
