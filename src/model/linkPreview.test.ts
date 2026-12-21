import { describe, expect, it } from "vitest";
import { BandCache, bandKey, bandTiles, LINK_PREVIEW, placePreview, previewBand, scrollToDestination } from "./linkPreview";

const A4 = { width: 595, height: 842 };
const wide = { width: 1600, height: 1000 };

describe("REQ-VIW-285 link preview band", () => {
  it("draws the page as wide as the popup and starts the headroom above the destination", () => {
    const b = previewBand(A4, 300, wide);
    expect(b.scale).toBeCloseTo(LINK_PREVIEW.width / A4.width);
    expect(b.width).toBeCloseTo(LINK_PREVIEW.width);
    expect(b.height).toBe(LINK_PREVIEW.height);
    expect(b.offset).toBeCloseTo(300 * b.scale - LINK_PREVIEW.headroom);
    expect(b.marker).toBeCloseTo(LINK_PREVIEW.headroom);
  });

  it("starts at the page top where the destination names no position or sits near the top", () => {
    expect(previewBand(A4, null, wide)).toMatchObject({ offset: 0, marker: null });
    expect(previewBand(A4, undefined, wide).offset).toBe(0);
    const near = previewBand(A4, 10, wide);
    expect(near.offset).toBe(0);
    expect(near.marker).toBeCloseTo(10 * near.scale);
  });

  it("keeps the band on the page near its bottom", () => {
    const b = previewBand(A4, 840, wide);
    expect(b.offset).toBeCloseTo(A4.height * b.scale - b.height);
    expect(b.marker!).toBeGreaterThan(LINK_PREVIEW.headroom);
  });

  it("clamps the scale for unusual page sizes", () => {
    expect(previewBand({ width: 100, height: 100 }, 0, wide).scale).toBe(LINK_PREVIEW.maxScale);
    const poster = previewBand({ width: 5000, height: 3000 }, 0, wide);
    expect(poster.scale).toBe(LINK_PREVIEW.minScale);
    expect(poster.width).toBe(LINK_PREVIEW.width);
  });

  it("zooms out to fit a small window less the gap on each side, rather than cropping the page", () => {
    const b = previewBand(A4, 300, { width: 300, height: 200 });
    expect(b.width).toBe(300 - 2 * LINK_PREVIEW.gap);
    expect(b.scale).toBeCloseTo((300 - 2 * LINK_PREVIEW.gap) / A4.width);
    expect(b.height).toBe(200 - 2 * LINK_PREVIEW.gap);
  });

  it("is no taller than a short page", () => {
    const b = previewBand({ width: 595, height: 100 }, 50, wide);
    expect(b.height).toBeCloseTo(100 * b.scale);
    expect(b.offset).toBe(0);
  });
});

describe("REQ-VIW-285 band tiles", () => {
  it("asks only for the tiles the band crosses and places them on the band's canvas", () => {
    const band = { scale: 1, width: 400, height: 300, offset: 400, marker: 28 };
    const plan = bandTiles(band, A4, 2);
    expect(plan).toMatchObject({ width: 800, height: 600 });
    expect(plan.tiles).toEqual([
      { x: 0, y: 1, left: 0, top: -288 },
      { x: 1, y: 1, left: 512, top: -288 },
      { x: 0, y: 2, left: 0, top: 224 },
      { x: 1, y: 2, left: 512, top: 224 },
    ]);
  });

  it("stays inside the page's tile grid", () => {
    const band = previewBand(A4, 840, wide);
    const plan = bandTiles(band, A4, band.scale);
    const rows = Math.ceil(Math.round(A4.height * band.scale) / 512);
    expect(plan.tiles.every((t) => t.y < rows && t.x === 0)).toBe(true);
    expect(plan.tiles.length).toBeGreaterThan(0);
  });
});

describe("REQ-VIW-285 popup placement", () => {
  const pane = { width: 1000, height: 800 };
  const size = { width: 400, height: 300 };

  it("goes below the link with a gap", () => {
    expect(placePreview({ left: 100, top: 100, right: 150, bottom: 110 }, size, pane)).toEqual({ left: 100, top: 120 });
  });

  it("goes above the link where it does not fit below", () => {
    expect(placePreview({ left: 100, top: 600, right: 150, bottom: 610 }, size, pane)).toEqual({ left: 100, top: 290 });
  });

  it("stays inside the pane", () => {
    expect(placePreview({ left: 900, top: 100, right: 950, bottom: 110 }, size, pane).left).toBe(1000 - 400 - 10);
    expect(placePreview({ left: -5, top: 100, right: 5, bottom: 110 }, size, pane).left).toBe(10);
    expect(placePreview({ left: 100, top: 50, right: 150, bottom: 700 }, size, pane).top).toBe(10);
  });
});

describe("REQ-VIW-285 band cache", () => {
  it("keeps the most recently used bands per document", () => {
    const cache = new BandCache<string>(2);
    cache.set(1, 0, "a", "A");
    cache.set(1, 0, "b", "B");
    expect(cache.get(1, 0, "a")).toBe("A");
    cache.set(1, 0, "c", "C");
    expect(cache.get(1, 0, "b")).toBeUndefined();
    expect(cache.get(1, 0, "a")).toBe("A");
    cache.set(2, 0, "a", "other");
    expect(cache.size(1)).toBe(2);
    expect(cache.get(2, 0, "a")).toBe("other");
  });

  it("drops a document's bands when its revision changes", () => {
    const cache = new BandCache<string>();
    cache.set(1, 0, "a", "A");
    expect(cache.get(1, 1, "a")).toBeUndefined();
    expect(cache.size(1)).toBe(0);
    expect(cache.get(1, 0, "a")).toBeUndefined();
  });

  it("keys a band by page, offset, scale and size", () => {
    const band = previewBand(A4, 300, wide);
    expect(bandKey(3, band, 1.5)).not.toBe(bandKey(4, band, 1.5));
    expect(bandKey(3, band, 1.5)).not.toBe(bandKey(3, band, 2));
    expect(bandKey(3, band, 1.5)).not.toBe(bandKey(3, previewBand(A4, 400, wide), 1.5));
  });
});

describe("REQ-VIW-250 scroll to a destination", () => {
  it("adds the page's distance and the zoomed destination to the scroll position", () => {
    expect(scrollToDestination(1000, 16, 100, 1.5)).toBe(1166);
    expect(scrollToDestination(1000, -300, 0, 2)).toBe(700);
  });
});
