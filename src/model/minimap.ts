export const MINIMAP_WIDTH = 110;

export type Box = { top: number; height: number };

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

export const minimapHeight = (pageWidth: number, pageHeight: number) => (MINIMAP_WIDTH * pageHeight) / pageWidth;

export function viewportBox(view: { scrollTop: number; clientHeight: number }, page: Box, strip: number): Box {
  const top = clamp(view.scrollTop - page.top, 0, page.height);
  const bottom = clamp(view.scrollTop + view.clientHeight - page.top, 0, page.height);
  return { top: (top / page.height) * strip, height: ((bottom - top) / page.height) * strip };
}

export function scrollForPoint(y: number, strip: number, view: { clientHeight: number; scrollHeight: number }, page: Box): number {
  const docY = page.top + (clamp(y, 0, strip) / strip) * page.height;
  return clamp(docY - view.clientHeight / 2, 0, Math.max(0, view.scrollHeight - view.clientHeight));
}
