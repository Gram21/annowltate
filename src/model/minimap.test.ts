import { expect, test } from "vitest";
import { minimapHeight, scrollForPoint, viewportBox } from "./minimap";

test("REQ-VIW-390 the viewport box covers the visible part of the page", () => {
  const page = { top: 0, height: 1000 };
  expect(viewportBox({ scrollTop: 250, clientHeight: 500 }, page, 200)).toEqual({ top: 50, height: 100 });
  expect(viewportBox({ scrollTop: 900, clientHeight: 500 }, page, 200)).toEqual({ top: 180, height: 20 });
  expect(viewportBox({ scrollTop: 0, clientHeight: 200 }, { top: 300, height: 1000 }, 100)).toEqual({ top: 0, height: 0 });
});

test("REQ-VIW-390 a click on the minimap centres the main view on that point", () => {
  const view = { clientHeight: 500, scrollHeight: 2000 };
  const page = { top: 0, height: 1000 };
  expect(scrollForPoint(100, 200, view, page)).toBe(250);
  expect(scrollForPoint(0, 200, view, page)).toBe(0);
  expect(scrollForPoint(200, 200, view, page)).toBe(750);
  expect(scrollForPoint(200, 200, { clientHeight: 500, scrollHeight: 900 }, page)).toBe(400);
  expect(scrollForPoint(100, 200, view, { top: 1000, height: 1000 })).toBe(1250);
});

test("REQ-VIW-390 the minimap keeps the page aspect ratio at the fixed width", () => {
  expect(minimapHeight(500, 1000)).toBe(220);
});
