import { expect, test } from "vitest";
import { isShape, regionOf, toggleTool, toPoints, wantsText } from "./markup";

test("REQ-ANN-10 drag in any direction gives a page-point region", () => {
  expect(regionOf({ x: 200, y: 100 }, { x: 100, y: 40 }, 2)).toEqual([50, 20, 50, 30]);
});

test("REQ-ANN-20 selecting the active tool again turns it off", () => {
  expect(toggleTool("highlight", "highlight")).toBeNull();
  expect(toggleTool("highlight", "underline")).toBe("underline");
  expect(toggleTool(null, "strikeout")).toBe("strikeout");
});

test("REQ-VIW-310 select tool toggles like markup tools", () => {
  expect(toggleTool(null, "select")).toBe("select");
  expect(toggleTool("select", "select")).toBeNull();
  expect(toggleTool("select", "highlight")).toBe("highlight");
});

test("REQ-ANN-30 shape tools are told apart from text markup", () => {
  expect(isShape("ink")).toBe(true);
  expect(isShape("highlight")).toBe(false);
  expect(isShape(null)).toBe(false);
  expect(wantsText("note")).toBe(true);
  expect(wantsText("rect")).toBe(false);
  expect(toPoints([{ x: 20, y: 40 }], 2)).toEqual([[10, 20]]);
});
