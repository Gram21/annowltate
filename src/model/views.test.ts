import { expect, test } from "vitest";
import { clampPage, nextMode, rows } from "./views";

test("REQ-VIW-160 single shows the current page, clamped", () => {
  expect(rows("single", 5, 2, false)).toEqual([[2]]);
  expect(rows("single", 5, 9, false)).toEqual([[4]]);
  expect(rows("single", 0, 0, false)).toEqual([]);
});
test("REQ-VIW-180/190 spread pairs pages, optionally with a cover", () => {
  expect(rows("spread", 5, 0, false)).toEqual([[0, 1], [2, 3], [4]]);
  expect(rows("spread", 5, 0, true)).toEqual([[0], [1, 2], [3, 4]]);
});
test("REQ-VIW-200 grid is one wrapping row and continuous is one page per row", () => {
  expect(rows("grid", 3, 0, false)).toEqual([[0, 1, 2]]);
  expect(rows("continuous", 3, 0, false)).toEqual([[0], [1], [2]]);
});
test("mode cycle and page clamp", () => {
  expect(nextMode("grid")).toBe("continuous");
  expect(clampPage(-3, 4)).toBe(0);
});
