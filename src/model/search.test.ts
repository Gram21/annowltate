import { expect, test } from "vitest";
import { firstFrom, wrapIndex, type Hit } from "./search";

const h = (page: number): Hit => ({ page, rects: [] });

test("REQ-VIW-330 next and previous wrap at the document end", () => {
  expect(wrapIndex(2, 3, 1)).toBe(0);
  expect(wrapIndex(0, 3, -1)).toBe(2);
  expect(wrapIndex(0, 0, 1)).toBe(-1);
});

test("REQ-VIW-320 the first match is the first one at or after the current page", () => {
  expect(firstFrom([h(1), h(3), h(5)], 2)).toBe(1);
  expect(firstFrom([h(1), h(3)], 4)).toBe(0);
  expect(firstFrom([], 0)).toBe(-1);
});
