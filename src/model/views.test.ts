import { expect, test } from "vitest";
import { clampPage, edgeStep, nextMode, pageAtScroll, rows } from "./views";

test("REQ-VIW-160 single shows the current page, clamped", () => {
  expect(rows("single", 5, 2, false)).toEqual([[2]]);
  expect(rows("single", 5, 9, false)).toEqual([[4]]);
  expect(rows("single", 0, 0, false)).toEqual([]);
});
test("REQ-VIW-180/190 spread pairs pages, optionally with a cover", () => {
  expect(rows("spread", 5, 0, false)).toEqual([[0, 1], [2, 3], [4]]);
  expect(rows("spread", 5, 0, true)).toEqual([[0], [1, 2], [3, 4]]);
});
test("REQ-VIW-200 grid is one wrapping row", () => {
  expect(rows("grid", 3, 0, false)).toEqual([[0, 1, 2]]);
});
test("REQ-VIW-150 continuous is one page per row", () => {
  expect(rows("continuous", 3, 0, false)).toEqual([[0], [1], [2]]);
});
test("REQ-VIW-170 REQ-VIW-175 wheel past the page edge moves to the neighbour page", () => {
  expect(edgeStep(120, false, true, 1, 3)).toEqual({ page: 2, edge: "top" });
  expect(edgeStep(-120, true, false, 1, 3)).toEqual({ page: 0, edge: "bottom" });
  expect(edgeStep(120, false, false, 1, 3)).toBeUndefined();
  expect(edgeStep(-120, false, true, 1, 3)).toBeUndefined();
  expect(edgeStep(120, true, true, 2, 3)).toBeUndefined();
  expect(edgeStep(-120, true, true, 0, 3)).toBeUndefined();
});
test("mode cycle and page clamp", () => {
  expect(nextMode("grid")).toBe("continuous");
  expect(clampPage(-3, 4)).toBe(0);
});

test("pageAtScroll finds the page containing viewTop via binary search", () => {
  expect(pageAtScroll([], 100)).toBe(0);
  const tops = [16, 828, 1640];
  expect(pageAtScroll(tops, 0)).toBe(0);
  expect(pageAtScroll(tops, 827)).toBe(0);
  expect(pageAtScroll(tops, 828)).toBe(1);
  expect(pageAtScroll(tops, 2000)).toBe(2);
});
