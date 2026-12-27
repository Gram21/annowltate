import { expect, test } from "vitest";
import { MINIMAP_MAX_HEIGHT, MINIMAP_MIN_VIEW, MINIMAP_WIDTH, minimapHeight, minimapPageX, minimapScale, pageTops, pagesIn, scrollLeftAfter, scrollTopAfter, stripOffset, viewportBox, visibleSpan } from "./minimap";

const A4_W = 595;
const A4_H = 842;

test("REQ-VIW-390 the overlay is capped at 170 px and 25% of the view height", () => {
  expect(MINIMAP_MAX_HEIGHT).toBe(170);
  expect(minimapHeight(400)).toBe(100);
  expect(minimapHeight(680)).toBe(170);
  expect(minimapHeight(1000)).toBe(170);
});

test("REQ-VIW-390 the overlay is hidden when the view is shorter than the minimum", () => {
  expect(minimapHeight(MINIMAP_MIN_VIEW - 1)).toBe(0);
  expect(minimapHeight(MINIMAP_MIN_VIEW)).toBe(60);
});

test("REQ-VIW-390 the page column uses the main view padding and gap", () => {
  expect(pageTops([100, 200, 100])).toEqual([16, 128, 340]);
});

test("REQ-VIW-390 the minimap scale maps the reference page width to the strip width", () => {
  expect(minimapScale(A4_W)).toBeCloseTo(MINIMAP_WIDTH / A4_W, 10);
});

test("REQ-VIW-390 page tops and strip pages follow the zoom-scaled heights at 400% zoom", () => {
  const zoom = 4;
  const heights = [A4_H * zoom, A4_H * zoom];
  const tops = pageTops(heights);
  const scale = minimapScale(A4_W * zoom);
  expect(tops).toEqual([16, 16 + A4_H * zoom + 12]);
  expect(tops[1]! * scale).toBeCloseTo((16 + A4_H * zoom + 12) * MINIMAP_WIDTH / (A4_W * zoom), 6);
  expect(heights[0]! * scale).toBeCloseTo(A4_H * MINIMAP_WIDTH / A4_W, 6);
});

test("REQ-VIW-390 the content scrolls under the fixed marker", () => {
  const scale = 0.2;
  const markerY = 80;
  const before = { scrollTop: 250, clientHeight: 500, scrollLeft: 0, clientWidth: 800, pageLeft: 0, pageWidth: 800 };
  const after = { ...before, scrollTop: 350 };
  expect(stripOffset(after, scale, markerY) - stripOffset(before, scale, markerY)).toBeCloseTo(-20, 10);
});

test("REQ-VIW-390 the viewport box is anchored at the marker and scales with the view", () => {
  const box = viewportBox({ scrollTop: 250, clientHeight: 500, scrollLeft: 0, clientWidth: 800, pageLeft: 0, pageWidth: 800 }, 0.2, 80);
  expect(box.top).toBeCloseTo(40, 10);
  expect(box.height).toBeCloseTo(100, 10);
});

test("REQ-VIW-390 the viewport box spans the full page width when the whole page is visible", () => {
  const scale = minimapScale(A4_W);
  const box = viewportBox({ scrollTop: 0, clientHeight: 500, scrollLeft: 0, clientWidth: 800, pageLeft: (800 - A4_W) / 2, pageWidth: A4_W }, scale, 80);
  expect(box.left).toBeCloseTo(0, 10);
  expect(box.width).toBeCloseTo(MINIMAP_WIDTH, 10);
});

test("REQ-VIW-390 the viewport box is narrower than the page when the page is wider than the view", () => {
  const scale = minimapScale(A4_W * 4);
  const pageWidth = A4_W * 4;
  const box = viewportBox({ scrollTop: 0, clientHeight: 500, scrollLeft: 400, clientWidth: 800, pageLeft: 0, pageWidth }, scale, 80);
  expect(box.width).toBeCloseTo(MINIMAP_WIDTH * 800 / pageWidth, 10);
  expect(box.left).toBeCloseTo(MINIMAP_WIDTH * 400 / pageWidth, 10);
});

test("REQ-VIW-390 the viewport box x offset is relative to the page left", () => {
  const scale = minimapScale(A4_W * 4);
  const box = viewportBox({ scrollTop: 0, clientHeight: 500, scrollLeft: 500, clientWidth: 800, pageLeft: 50, pageWidth: A4_W * 4 }, scale, 80);
  expect(box.left).toBeCloseTo(MINIMAP_WIDTH * 450 / (A4_W * 4), 10);
});

test("REQ-VIW-390 the viewport box stays inside the page at both edges", () => {
  const pageWidth = A4_W * 4;
  const scale = minimapScale(pageWidth);
  const atStart = viewportBox({ scrollTop: 0, clientHeight: 500, scrollLeft: -200, clientWidth: 800, pageLeft: 0, pageWidth }, scale, 80);
  expect(atStart.left).toBeCloseTo(0, 10);
  const atEnd = viewportBox({ scrollTop: 0, clientHeight: 500, scrollLeft: pageWidth - 800, clientWidth: 800, pageLeft: 0, pageWidth }, scale, 80);
  expect(atEnd.left + atEnd.width).toBeCloseTo(MINIMAP_WIDTH, 10);
  const past = viewportBox({ scrollTop: 0, clientHeight: 500, scrollLeft: pageWidth + 300, clientWidth: 800, pageLeft: 0, pageWidth }, scale, 80);
  expect(past.left).toBeCloseTo(MINIMAP_WIDTH, 10);
  expect(past.width).toBeCloseTo(0, 10);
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

test("REQ-VIW-390 a click or drag scrolls the main view vertically and stays inside the document", () => {
  const view = { scrollTop: 250, clientHeight: 500, scrollHeight: 2000 };
  expect(scrollTopAfter(view, 380)).toBe(630);
  expect(scrollTopAfter(view, 5000)).toBe(1500);
  expect(scrollTopAfter(view, -1000)).toBe(0);
  expect(scrollTopAfter({ ...view, scrollHeight: 400 }, 100)).toBe(0);
});

test("REQ-VIW-390 a click or drag scrolls the main view horizontally and stays inside the page", () => {
  const view = { scrollLeft: 400, clientWidth: 800, scrollWidth: 2400 };
  expect(scrollLeftAfter(view, 300)).toBe(700);
  expect(scrollLeftAfter(view, 5000)).toBe(1600);
  expect(scrollLeftAfter(view, -1000)).toBe(0);
  expect(scrollLeftAfter({ ...view, scrollWidth: 800 }, 100)).toBe(0);
});

test("minimapPageX centers narrower pages in the minimap strip", () => {
  expect(minimapPageX(500, 0.2)).toBe(0);
  expect(minimapPageX(300, 0.2)).toBe(20);
});

