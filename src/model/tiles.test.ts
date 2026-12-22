import { expect, test } from "vitest";
import { tileGrid } from "./tiles";

test("REQ-VIW tile grid covers the page", () => {
  expect(tileGrid(100, 100, 1)).toEqual([{ x: 0, y: 0, w: 100, h: 100 }]);
  expect(tileGrid(600, 300, 1)).toEqual([{ x: 0, y: 0, w: 512, h: 300 }, { x: 1, y: 0, w: 88, h: 300 }]);
  expect(tileGrid(512, 513, 1)).toHaveLength(2);
  expect(tileGrid(595.28, 841.89, 2)).toHaveLength(3 * 4);
});
