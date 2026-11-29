import { expect, test } from "vitest";
import { defaultStyle, hexToRgb, isShape, markupColor, regionOf, spanRegions, styleColors, toggleTool, toPoints, wantsText, withColor } from "./markup";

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

test("REQ-FRM-140 the style palette offers process inks, gray, black and white", () => {
  expect(styleColors).toEqual(expect.arrayContaining([[0, 174, 239], [236, 0, 140], [128, 128, 128], [20, 20, 20], [255, 255, 255]]));
});

test("REQ-ANN-40 the style palette has six colors and new annotations keep per-kind colors by default", () => {
  expect(styleColors.length).toBeGreaterThanOrEqual(6);
  expect(defaultStyle).toEqual({ rgb: null, width: 2, opacity: 1 });
});

test("REQ-ANN-40 the default highlight color is yellow and part of the palette", () => {
  expect(markupColor.highlight).toEqual([255, 235, 0]);
  expect(styleColors).toContainEqual(markupColor.highlight);
});

test("REQ-ANN-60 a custom RGB value parses from hex and joins the palette once", () => {
  expect(hexToRgb("#10ff80")).toEqual([16, 255, 128]);
  expect(hexToRgb("10ff80")).toBeNull();
  expect(withColor(styleColors, [1, 2, 3])).toHaveLength(styleColors.length + 1);
  expect(withColor(styleColors, styleColors[0]!)).toHaveLength(styleColors.length);
});

test("REQ-ANN-30 a selection over three pages gives one region per page", () => {
  const sizes = Array.from({ length: 3 }, () => ({ width: 600, height: 800 }));
  const forward = spanRegions(0, { x: 100, y: 400 }, 2, { x: 50, y: 200 }, sizes, 2);
  expect(forward).toEqual([
    { page: 0, region: [0, 200, 600, 600] },
    { page: 1, region: [0, 0, 600, 800] },
    { page: 2, region: [0, 0, 600, 100] },
  ]);
  expect(spanRegions(2, { x: 50, y: 200 }, 0, { x: 100, y: 400 }, sizes, 2)).toEqual(forward);
});

test("REQ-ANN-30 a selection inside one page keeps the dragged region", () => {
  expect(spanRegions(1, { x: 20, y: 20 }, 1, { x: 60, y: 40 }, [], 1)).toEqual([{ page: 1, region: [20, 20, 40, 20] }]);
});
