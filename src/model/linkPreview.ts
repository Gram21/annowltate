import { detectEntryBox, type PreviewTextItem } from "./entryBox";
import { TILE_SIZE } from "./tiles";

/** REQ-VIW-285: the numbers of the link hover preview, after SaiLoR's. Lengths are CSS px. */
export const LINK_PREVIEW = {
  /** How long the pointer rests on a link before the preview opens, so moving across text does not flash previews. */
  delayMs: 180,
  /** Size cap of the shown crop. A larger crop is scaled down to fit, never clipped. */
  maxWidth: 560,
  maxHeight: 240,
  /** Page shown left of and above the destination when no entry is found. */
  pad: 6,
  /** A crop smaller than this, a destination at the very page edge, shows no preview. */
  minWidth: 40,
  minHeight: 12,
  /** Space between the popup and the link. */
  gap: 6,
  /** The popup goes above the link when the room below is less than its height plus this. */
  flipRoom: 12,
  /** Bounds of the popup's left edge from the window's left and right edge. */
  edgeLeft: 8,
  edgeRight: 16,
  /** Padding plus border of the popup frame on each side; `.link-preview` in theme.css. */
  frame: 5,
  /** Rendered previews and page word lists kept per document. */
  cache: 24,
} as const;

export type Size = { width: number; height: number };
export type Box = { left: number; top: number; right: number; bottom: number };

/** The part of the target page the popup shows: `x`, `y`, `w`, `h` in points, drawn at `scale` CSS px per point as `width` x `height` CSS px. */
export type Crop = { x: number; y: number; w: number; h: number; scale: number; width: number; height: number };

const clamp = (value: number, low: number, high: number) => Math.min(Math.max(value, low), high);

/**
 * REQ-VIW-285: the crop of a page of `page` points for a destination at `left`, `top` (points from the page's top-left,
 * `null` where the destination leaves them open), measured at the viewer's `zoom`. The crop fits the destination's entry
 * found in `words`. Without one it is a page-wide window from the destination to the right page edge, as high as the
 * size cap's aspect ratio allows. The crop is scaled down to fit the size cap and the window `pane`; `null` if it is too
 * small to show.
 */
export function previewCrop(words: PreviewTextItem[], page: Size, left: number | null | undefined, top: number | null | undefined, zoom: number, pane: Size): Crop | null {
  const { maxWidth, maxHeight, pad, minWidth, minHeight, edgeLeft, edgeRight, frame } = LINK_PREVIEW;
  const k = zoom;
  const W = page.width * k;
  const H = page.height * k;
  const destX = left === null || left === undefined ? null : clamp(left, 0, page.width);
  const destY = top === null || top === undefined ? 0 : clamp(top, 0, page.height);
  const entry = detectEntryBox(words, destX, destY, page.height);
  let crop: { x: number; y: number; w: number; h: number };
  if (entry) crop = { x: entry.x * k, y: entry.y * k, w: entry.w * k, h: entry.h * k };
  else {
    const x = Math.max(0, (destX ?? 0) * k - pad);
    const y = Math.max(0, destY * k - pad);
    const w = W - x;
    crop = { x, y, w, h: w * (maxHeight / maxWidth) };
  }
  crop.x = Math.max(0, crop.x);
  crop.y = Math.max(0, crop.y);
  crop.w = Math.min(crop.w, W - crop.x);
  crop.h = Math.min(crop.h, H - crop.y);
  if (crop.w < minWidth || crop.h < minHeight) return null;
  const room = { width: pane.width - edgeLeft - edgeRight - 2 * frame, height: pane.height - 2 * edgeLeft - 2 * frame };
  const fit = Math.max(0.01, Math.min(1, maxWidth / crop.w, maxHeight / crop.h, room.width / crop.w, room.height / crop.h));
  return { x: crop.x / k, y: crop.y / k, w: crop.w / k, h: crop.h / k, scale: k * fit, width: Math.round(crop.w * fit), height: Math.round(crop.h * fit) };
}

/** A tile the crop needs, and where its top-left corner lands on the crop's canvas, in device px. */
export type CropTile = { x: number; y: number; left: number; top: number };

/**
 * REQ-VIW-285: the tiles of the page drawn at `pixelScale` device px per point that cover `crop`, and the device px size
 * of the canvas the crop is composed on. Only the tiles the crop crosses are asked for, not the whole page.
 */
export function cropTiles(crop: Crop, page: Size, pixelScale: number): { width: number; height: number; tiles: CropTile[] } {
  const x0 = Math.round(crop.x * pixelScale);
  const y0 = Math.round(crop.y * pixelScale);
  const width = Math.max(1, Math.round(crop.w * pixelScale));
  const height = Math.max(1, Math.round(crop.h * pixelScale));
  const cols = Math.ceil(Math.max(1, Math.round(page.width * pixelScale)) / TILE_SIZE);
  const rows = Math.ceil(Math.max(1, Math.round(page.height * pixelScale)) / TILE_SIZE);
  const tiles: CropTile[] = [];
  for (let y = Math.floor(y0 / TILE_SIZE); y < Math.min(rows, Math.ceil((y0 + height) / TILE_SIZE)); y++) {
    for (let x = Math.floor(x0 / TILE_SIZE); x < Math.min(cols, Math.ceil((x0 + width) / TILE_SIZE)); x++) {
      tiles.push({ x, y, left: x * TILE_SIZE - x0, top: y * TILE_SIZE - y0 });
    }
  }
  return { width, height, tiles };
}

/**
 * REQ-VIW-285: the popup of outer size `popup` sits left-aligned with the link, `gap` below it, and goes above the link
 * when the room below is short and there is more room above.
 */
export function placePreview(link: Box, popup: Size, pane: Size): { left: number; top: number } {
  const { gap, flipRoom, edgeLeft, edgeRight } = LINK_PREVIEW;
  const below = pane.height - link.bottom;
  const up = below < popup.height + flipRoom && link.top > below;
  return {
    left: Math.max(edgeLeft, Math.min(link.left, pane.width - popup.width - edgeRight)),
    top: up ? link.top - gap - popup.height : link.bottom + gap,
  };
}

/** REQ-VIW-285: cache key of a rendered crop: the page and every number that changes its pixels. */
export const cropKey = (page: number, crop: Crop, pixelScale: number) =>
  `${page}@${crop.x.toFixed(1)},${crop.y.toFixed(1)},${crop.w.toFixed(1)}x${crop.h.toFixed(1)}@${pixelScale}`;

/**
 * REQ-VIW-285: per document cache of at most `limit` entries, least recently used out first. Entries of an older
 * revision of the document are gone: a rebuild changes what the links lead to.
 */
export class BandCache<T> {
  private docs = new Map<number, { rev: number; entries: Map<string, T> }>();

  constructor(private limit: number = LINK_PREVIEW.cache) {}

  private of(doc: number, rev: number) {
    const own = this.docs.get(doc);
    if (own?.rev === rev) return own.entries;
    const entries = new Map<string, T>();
    this.docs.set(doc, { rev, entries });
    return entries;
  }

  get(doc: number, rev: number, key: string): T | undefined {
    const own = this.docs.get(doc);
    if (!own) return undefined;
    if (own.rev !== rev) {
      this.docs.delete(doc);
      return undefined;
    }
    const hit = own.entries.get(key);
    if (hit !== undefined) {
      own.entries.delete(key);
      own.entries.set(key, hit);
    }
    return hit;
  }

  set(doc: number, rev: number, key: string, value: T) {
    const entries = this.of(doc, rev);
    entries.delete(key);
    entries.set(key, value);
    for (const old of [...entries.keys()].slice(0, Math.max(0, entries.size - this.limit))) entries.delete(old);
  }

  delete(doc: number): void {
    this.docs.delete(doc);
  }

  clear(): void {
    this.docs.clear();
  }

  size(doc: number) {
    return this.docs.get(doc)?.entries.size ?? 0;
  }
}

/** REQ-VIW-250: the scroll position that puts `top` points of a page at the top of the view. `pageTop` is the page's distance from the view's top edge. */
export const scrollToDestination = (scrollTop: number, pageTop: number, top: number, zoom: number) => scrollTop + pageTop + top * zoom;
