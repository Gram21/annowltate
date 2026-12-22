import { expect, test } from "vitest";
import { MAX_ZOOM, MIN_ZOOM, fitPage, fitWidth, scrollAfterZoom, tileScale, zoomIn, zoomOut } from "./zoom";

test("REQ-VIW-110 zoom steps are clamped to 25 to 800 percent", () => {
  expect([MIN_ZOOM, MAX_ZOOM]).toEqual([0.25, 8]);
  expect(zoomIn(1)).toBe(1.25);
  expect(zoomIn(MAX_ZOOM)).toBe(MAX_ZOOM);
  expect(zoomOut(MIN_ZOOM)).toBe(MIN_ZOOM);
  expect(zoomOut(zoomIn(1))).toBeCloseTo(1);
});
test("REQ-VIW-130 the document point under the pointer keeps its screen position", () => {
  const [scroll, pointer, from, to] = [300, 120, 1, 2];
  const point = (scroll + pointer) / from;
  const next = scrollAfterZoom(scroll, pointer, from, to);
  expect(point * to - next).toBeCloseTo(pointer);
  expect(scrollAfterZoom(0, 0, 1, 2)).toBe(0);
});
test("REQ-VIW-120 fit width and fit page use the limiting side", () => {
  expect(fitWidth(600, 300)).toBe(2);
  expect(fitWidth(10, 1000)).toBe(MIN_ZOOM);
  expect(fitPage(600, 300, 300, 600)).toBe(0.5);
  expect(fitPage(600, 1200, 300, 600)).toBe(2);
});
test("REQ-VIW-140 tile scale follows zoom and device pixel ratio", () => {
  expect(tileScale(1.333, 2)).toBe(2.666);
  expect(1.25 ** 3 / tileScale(1.25 ** 3, 2)).toBe(1 / 2);
  expect(tileScale(8, 3)).toBe(16);
});
