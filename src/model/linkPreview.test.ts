import { describe, expect, it } from "vitest";
import type { PreviewTextItem } from "./entryBox";
import { BandCache, cropKey, cropTiles, LINK_PREVIEW, placePreview, previewCrop, scrollToDestination, type Crop } from "./linkPreview";

const A4 = { width: 595, height: 842 };
const wide = { width: 1600, height: 1000 };

const line = (y: number, x: number, words: string[], wordW = 30): PreviewTextItem[] => words.map((str, i) => ({ str, x: x + i * (wordW + 4), y, w: wordW, h: 10 }));

/** A numbered reference list: entries at x=50, hanging-indent continuations at x=65. */
const references = (): PreviewTextItem[] => [
  ...line(100, 50, ["12.", "Author,", "A.:", "Earlier", "work"]),
  ...line(130, 50, ["13.", "Stacy,", "W.,", "Macmillan,", "J.:", "Cognitive"]),
  ...line(144, 65, ["bias", "in", "software", "engineering.", "Commun.", "ACM"]),
  ...line(158, 65, ["38(6),", "57-63", "(1995)"]),
  ...line(172, 50, ["14.", "Tang,", "A.:", "Software", "designers,", "are"]),
];

describe("REQ-VIW-285 link preview crop", () => {
  it("fits the crop to the destination's entry and shows it at the viewer zoom", () => {
    const crop = previewCrop(references(), A4, 50, 128, 1.5, wide)!;
    expect(crop.y).toBeLessThanOrEqual(130);
    expect(crop.y + crop.h).toBeGreaterThanOrEqual(168);
    expect(crop.y + crop.h).toBeLessThanOrEqual(172);
    expect(crop.x).toBeLessThanOrEqual(50);
    expect(crop.scale).toBe(1.5);
    expect(crop.width).toBe(Math.round(crop.w * 1.5));
    expect(crop.height).toBe(Math.round(crop.h * 1.5));
  });

  it("scales a large crop down to the size cap and keeps all of it", () => {
    const crop = previewCrop(references(), A4, 50, 128, 4, wide)!;
    expect(crop.width).toBeLessThanOrEqual(LINK_PREVIEW.maxWidth);
    expect(crop.height).toBeLessThanOrEqual(LINK_PREVIEW.maxHeight);
    expect(crop.w).toBeCloseTo(previewCrop(references(), A4, 50, 128, 1, wide)!.w);
    expect(crop.scale).toBeCloseTo(crop.width / crop.w, 1);
  });

  it("scales the crop down to fit a small window", () => {
    const crop = previewCrop([], A4, 0, 0, 1, { width: 300, height: 600 })!;
    expect(crop.width + 2 * LINK_PREVIEW.frame).toBeLessThanOrEqual(300 - LINK_PREVIEW.edgeLeft - LINK_PREVIEW.edgeRight);
    expect(crop.w).toBe(A4.width);
  });

  it("falls back to a window from the destination to the right page edge in the size cap's aspect ratio", () => {
    const crop = previewCrop([], A4, 100, 200, 1, wide)!;
    expect(crop.x).toBe(100 - LINK_PREVIEW.pad);
    expect(crop.y).toBe(200 - LINK_PREVIEW.pad);
    expect(crop.w).toBe(A4.width - crop.x);
    expect(crop.h).toBeCloseTo(crop.w * (LINK_PREVIEW.maxHeight / LINK_PREVIEW.maxWidth));
    expect(crop.width).toBe(Math.round(crop.w));
  });

  it("starts the fallback at the page's top-left where the destination names no position", () => {
    const crop = previewCrop([], A4, null, null, 1, wide)!;
    expect(crop).toMatchObject({ x: 0, y: 0, w: A4.width, width: LINK_PREVIEW.maxWidth, height: LINK_PREVIEW.maxHeight });
  });

  it("keeps the fallback on the page and shows nothing for a destination at the very page edge", () => {
    const low = previewCrop([], A4, 0, 830, 1, wide)!;
    expect(low.y + low.h).toBeCloseTo(A4.height);
    expect(previewCrop([], A4, 0, 840, 1, wide)).toBeNull();
    expect(previewCrop([], A4, 580, 100, 1, wide)).toBeNull();
  });
});

describe("REQ-VIW-285 crop tiles", () => {
  it("asks only for the tiles the crop crosses and places them on the crop's canvas", () => {
    const crop: Crop = { x: 300, y: 400, w: 300, h: 100, scale: 1, width: 300, height: 100 };
    expect(cropTiles(crop, A4, 2)).toEqual({
      width: 600,
      height: 200,
      tiles: [
        { x: 1, y: 1, left: -88, top: -288 },
        { x: 2, y: 1, left: 424, top: -288 },
      ],
    });
  });

  it("stays inside the page's tile grid", () => {
    const crop: Crop = { x: 0, y: 800, w: 595, h: 42, scale: 1, width: 595, height: 42 };
    const plan = cropTiles(crop, A4, 1);
    expect(plan.tiles.map((t) => [t.x, t.y])).toEqual([[0, 1], [1, 1]]);
  });
});

describe("REQ-VIW-285 popup placement", () => {
  const pane = { width: 1000, height: 800 };
  const size = { width: 300, height: 200 };

  it("sits left-aligned with the link, below it", () => {
    expect(placePreview({ left: 100, top: 100, right: 150, bottom: 110 }, size, pane)).toEqual({ left: 100, top: 116 });
  });

  it("goes above the link when the room below is short and there is more room above", () => {
    expect(placePreview({ left: 100, top: 690, right: 150, bottom: 700 }, size, pane)).toEqual({ left: 100, top: 484 });
    expect(placePreview({ left: 100, top: 50, right: 150, bottom: 600 }, size, pane).top).toBe(606);
  });

  it("keeps its left edge inside the window", () => {
    expect(placePreview({ left: 900, top: 100, right: 950, bottom: 110 }, size, pane).left).toBe(1000 - 300 - 16);
    expect(placePreview({ left: 2, top: 100, right: 20, bottom: 110 }, size, pane).left).toBe(8);
  });
});

describe("REQ-VIW-285 preview cache", () => {
  it("keeps the most recently used entries per document", () => {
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

  it("drops a document's entries when its revision changes", () => {
    const cache = new BandCache<string>();
    cache.set(1, 0, "a", "A");
    expect(cache.get(1, 1, "a")).toBeUndefined();
    expect(cache.size(1)).toBe(0);
    expect(cache.get(1, 0, "a")).toBeUndefined();
  });

  it("supports delete and clear and does not allocate on cache miss", () => {
    const cache = new BandCache<string>();
    expect(cache.get(99, 0, "x")).toBeUndefined();
    expect(cache.size(99)).toBe(0);
    cache.set(1, 0, "a", "A");
    cache.set(2, 0, "b", "B");
    cache.delete(1);
    expect(cache.size(1)).toBe(0);
    expect(cache.size(2)).toBe(1);
    cache.clear();
    expect(cache.size(2)).toBe(0);
  });

  it("keys a crop by page, rectangle and scale", () => {
    const crop: Crop = { x: 1, y: 2, w: 3, h: 4, scale: 1, width: 3, height: 4 };
    expect(cropKey(3, crop, 1.5)).not.toBe(cropKey(4, crop, 1.5));
    expect(cropKey(3, crop, 1.5)).not.toBe(cropKey(3, crop, 2));
    expect(cropKey(3, crop, 1.5)).not.toBe(cropKey(3, { ...crop, y: 3 }, 1.5));
  });
});

describe("REQ-VIW-250 scroll to a destination", () => {
  it("adds the page's distance and the zoomed destination to the scroll position", () => {
    expect(scrollToDestination(1000, 16, 100, 1.5)).toBe(1166);
    expect(scrollToDestination(1000, -300, 0, 2)).toBe(700);
  });
});
