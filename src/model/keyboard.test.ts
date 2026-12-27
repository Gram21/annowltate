import { describe, expect, it } from "vitest";
import { KEY_STEP, KEY_STEP_LARGE, arrowDelta, boundsOf, clampPt, clientToPage, movedRect, resizedRect, shapeFromPoints } from "./keyboard";

describe("REQ-NFR-210 keyboard geometry", () => {
  it("steps the virtual cursor by a small or a large page-unit delta", () => {
    expect(arrowDelta("ArrowRight", false)).toEqual({ x: KEY_STEP, y: 0 });
    expect(arrowDelta("ArrowUp", true)).toEqual({ x: 0, y: -KEY_STEP_LARGE });
    expect(arrowDelta("Enter", false)).toBeNull();
  });

  it("clamps the cursor to the page bounds", () => {
    expect(clampPt({ x: -5, y: 900 }, { width: 612, height: 792 })).toEqual({ x: 0, y: 792 });
  });

  it("builds a normalized rectangle from two points in any drag direction", () => {
    expect(shapeFromPoints({ x: 110, y: 80 }, { x: 10, y: 20 })).toEqual([10, 20, 100, 60]);
    expect(boundsOf([{ x: 5, y: 5 }, { x: 1, y: 9 }, { x: 3, y: 2 }])).toEqual([1, 2, 4, 7]);
  });

  it("moves a rectangle by a delta and keeps its size", () => {
    expect(movedRect([10, 20, 30, 40], { x: -2, y: 20 })).toEqual([8, 40, 30, 40]);
  });

  it("resizes a rectangle by a delta and keeps at least one unit", () => {
    expect(resizedRect([10, 20, 30, 40], { x: 5, y: -2 })).toEqual([10, 20, 35, 38]);
    expect(resizedRect([10, 20, 3, 4], { x: -20, y: -20 })).toEqual([10, 20, 1, 1]);
  });

  it("maps client coordinates to page coordinates", () => {
    expect(clientToPage(140, 220, { left: 40, top: 20 }, 2)).toEqual([50, 100]);
  });
});
