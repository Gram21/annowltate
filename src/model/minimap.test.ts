import { expect, test } from "vitest";
import { MINIMAP_WIDTH, minimapHeight, minimapScale, pageTops, pagesIn, scrollTopAfter, stripOffset, viewportBox, visibleSpan } from "./minimap";

const A4 = Math.SQRT2;

test("REQ-VIW-390 the minimap shows a full A4 page and up to 70% of a tall view", () => {
  expect(minimapHeight(800, A4)).toBe(560);
  expect(minimapHeight(1000, A4)).toBe(700);
  expect(minimapHeight(800, A4)).toBeGreaterThanOrEqual(1.5 * MINIMAP_WIDTH * A4);
});

test("REQ-VIW-390 a short view keeps one full A4 page when the view allows it", () => {
  expect(minimapHeight(300, A4)).toBeCloseTo(210, 5);
  expect(minimapHeight(300, A4)).toBeGreaterThanOrEqual(MINIMAP_WIDTH * A4);
  expect(minimapHeight(200, A4)).toBe(176);
});

test("REQ-VIW-390 the page column uses the main view padding and gap", () => {
  expect(pageTops([100, 200, 100])).toEqual([16, 128, 340]);
});

test("REQ-VIW-390 the minimap scale maps the reference page width to the strip width", () => {
  expect(minimapScale(595)).toBeCloseTo(MINIMAP_WIDTH / 595, 10);
});

test("REQ-VIW-390 the content scrolls under the fixed marker", () => {
  const scale = 0.2;
  const markerY = 80;
  const before = { scrollTop: 250, clientHeight: 500 };
  const after = { scrollTop: 350, clientHeight: 500 };
  expect(stripOffset(after, scale, markerY) - stripOffset(before, scale, markerY)).toBeCloseTo(-20, 10);
});

test("REQ-VIW-390 the viewport box is anchored at the marker and scales with the view", () => {
  expect(viewportBox({ scrollTop: 250, clientHeight: 500 }, 0.2, 80)).toEqual({ top: 40, height: 100 });
});

test("REQ-VIW-390 the span covers the pages that the minimap shows", () => {
  expect(visibleSpan({ scrollTop: 250, clientHeight: 500 }, 0.2, 80, 200)).toEqual({ top: 50, bottom: 1050 });
  const tops = [16, 128, 340];
  const heights = [100, 200, 100];
  expect(pagesIn(tops, heights, { top: 100, bottom: 200 })).toEqual([0, 1]);
  expect(pagesIn(tops, heights, { top: 116, bottom: 120 })).toEqual([0, -1]);
  expect(pagesIn(tops, heights, { top: 340, bottom: 350 })).toEqual([2, 2]);
  expect(pagesIn(tops, heights, { top: 5000, bottom: 6000 })).toEqual([0, -1]);
});

test("REQ-VIW-390 a click or drag scrolls the main view and stays inside the document", () => {
  const view = { scrollTop: 250, clientHeight: 500, scrollHeight: 2000 };
  expect(scrollTopAfter(view, 380)).toBe(630);
  expect(scrollTopAfter(view, 5000)).toBe(1500);
  expect(scrollTopAfter(view, -1000)).toBe(0);
  expect(scrollTopAfter({ ...view, scrollHeight: 400 }, 100)).toBe(0);
});
