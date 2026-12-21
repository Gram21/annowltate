import { TILE_SIZE } from "./tiles";

/** REQ-VIW-285: the numbers of the link hover preview. Lengths are CSS px. */
export const LINK_PREVIEW = {
  /** How long the pointer rests on a link before the preview opens. */
  delayMs: 180,
  /** Popup width, which is also the width the target page is drawn at. */
  width: 400,
  height: 300,
  /** Page shown above the destination. */
  headroom: 28,
  /** Bounds on the page scale, for unusual page sizes. */
  minScale: 0.4,
  maxScale: 2.5,
  /** Space between the popup and the link or the edge of the window. */
  gap: 10,
  /** Rendered bands kept per document. */
  cache: 24,
} as const;

export type Size = { width: number; height: number };
export type Box = { left: number; top: number; right: number; bottom: number };

/** The part of the target page the popup shows. `offset` is the band's top on the page drawn at `scale`, `marker` the destination's y inside the band, or `null` where the destination names no position. */
export type Band = { scale: number; width: number; height: number; offset: number; marker: number | null };

const clamp = (value: number, low: number, high: number) => Math.min(Math.max(value, low), high);

/**
 * REQ-VIW-285: the band of a page of `page` points that starts `headroom` px above `top` (points from the top of the page).
 * The page is drawn as wide as the popup. A popup larger than `pane` less `gap` on each side is cut down to fit, so a
 * narrow window zooms the preview out rather than cropping the page.
 */
export function previewBand(page: Size, top: number | null | undefined, pane: Size): Band {
  const { width, height, headroom, minScale, maxScale, gap } = LINK_PREVIEW;
  const room = Math.max(1, Math.min(width, pane.width - 2 * gap));
  const scale = clamp(room / page.width, minScale, maxScale);
  const full = { width: page.width * scale, height: page.height * scale };
  const shown = { width: Math.min(room, full.width), height: Math.max(1, Math.min(height, pane.height - 2 * gap, full.height)) };
  const at = top === null || top === undefined ? 0 : clamp(top, 0, page.height) * scale;
  const offset = clamp(at - headroom, 0, Math.max(0, full.height - shown.height));
  return { scale, ...shown, offset, marker: top === null || top === undefined ? null : at - offset };
}

/** A tile the band needs, and where its top-left corner lands on the band's canvas, in device px. */
export type BandTile = { x: number; y: number; left: number; top: number };

/**
 * REQ-VIW-285: the tiles of the page drawn at `pixelScale` device px per point that cover `band`, and the device px
 * size of the canvas the band is composed on. Only the tiles the band crosses are asked for, not the whole page.
 */
export function bandTiles(band: Band, page: Size, pixelScale: number): { width: number; height: number; tiles: BandTile[] } {
  const k = pixelScale / band.scale;
  const width = Math.max(1, Math.round(band.width * k));
  const height = Math.max(1, Math.round(band.height * k));
  const y0 = Math.round(band.offset * k);
  const cols = Math.ceil(Math.max(1, Math.round(page.width * pixelScale)) / TILE_SIZE);
  const rows = Math.ceil(Math.max(1, Math.round(page.height * pixelScale)) / TILE_SIZE);
  const tiles: BandTile[] = [];
  for (let y = Math.floor(y0 / TILE_SIZE); y < Math.min(rows, Math.ceil((y0 + height) / TILE_SIZE)); y++) {
    for (let x = 0; x < Math.min(cols, Math.ceil(width / TILE_SIZE)); x++) tiles.push({ x, y, left: x * TILE_SIZE, top: y * TILE_SIZE - y0 });
  }
  return { width, height, tiles };
}

/** REQ-VIW-285: the popup goes below the link, or above it where it does not fit below, and stays `gap` inside the pane. */
export function placePreview(link: Box, popup: Size, pane: Size): { left: number; top: number } {
  const { gap } = LINK_PREVIEW;
  const below = link.bottom + gap;
  const top = below + popup.height + gap > pane.height ? Math.max(gap, link.top - popup.height - gap) : below;
  return { left: clamp(link.left, gap, Math.max(gap, pane.width - popup.width - gap)), top };
}

/** REQ-VIW-285: cache key of a band: the page and every number that changes its pixels. */
export const bandKey = (page: number, band: Band, pixelScale: number) =>
  `${page}@${band.offset.toFixed(1)}@${pixelScale}@${Math.round(band.width)}x${Math.round(band.height)}`;

/**
 * REQ-VIW-285: rendered bands per document, at most `limit` each, least recently used out first. A band of an older
 * revision of the document is gone: a rebuild changes what the links lead to.
 */
export class BandCache<T> {
  private docs = new Map<number, { rev: number; bands: Map<string, T> }>();

  constructor(private limit: number = LINK_PREVIEW.cache) {}

  private of(doc: number, rev: number) {
    const own = this.docs.get(doc);
    if (own?.rev === rev) return own.bands;
    const bands = new Map<string, T>();
    this.docs.set(doc, { rev, bands });
    return bands;
  }

  get(doc: number, rev: number, key: string): T | undefined {
    const bands = this.of(doc, rev);
    const hit = bands.get(key);
    if (hit !== undefined) {
      bands.delete(key);
      bands.set(key, hit);
    }
    return hit;
  }

  set(doc: number, rev: number, key: string, value: T) {
    const bands = this.of(doc, rev);
    bands.delete(key);
    bands.set(key, value);
    for (const old of [...bands.keys()].slice(0, Math.max(0, bands.size - this.limit))) bands.delete(old);
  }

  size(doc: number) {
    return this.docs.get(doc)?.bands.size ?? 0;
  }
}

/** REQ-VIW-250: the scroll position that puts `top` points of a page at the top of the view. `pageTop` is the page's distance from the view's top edge. */
export const scrollToDestination = (scrollTop: number, pageTop: number, top: number, zoom: number) => scrollTop + pageTop + top * zoom;
