import { expect, test } from "vitest";
import { isCollapsed, joinText, ordered, pageRanges, selectAll, stepFocus, TEXT_END, type TextSel } from "./textsel";

const sel = (anchor: [number, number], focus: [number, number]): TextSel => ({
  doc: 1,
  anchor: { page: anchor[0], index: anchor[1] },
  focus: { page: focus[0], index: focus[1] },
});

test("REQ-VIW-315 the selection order does not depend on the drag direction", () => {
  expect(ordered(sel([0, 5], [0, 2]))).toEqual([{ page: 0, index: 2 }, { page: 0, index: 5 }]);
  expect(ordered(sel([2, 1], [0, 9]))).toEqual([{ page: 0, index: 9 }, { page: 2, index: 1 }]);
});

test("REQ-VIW-315 a collapsed selection has the same anchor and focus", () => {
  expect(isCollapsed(sel([1, 4], [1, 4]))).toBe(true);
  expect(isCollapsed(sel([1, 4], [1, 5]))).toBe(false);
});

test("REQ-ANN-30 one page gives one inclusive range", () => {
  expect(pageRanges(sel([3, 7], [3, 12]))).toEqual([{ page: 3, start: 7, end: 12 }]);
});

test("REQ-ANN-30 a selection over three pages gives a tail, a full middle and a head range", () => {
  expect(pageRanges(sel([2, 40], [0, 9]))).toEqual([
    { page: 0, start: 9, end: TEXT_END },
    { page: 1, start: 0, end: TEXT_END },
    { page: 2, start: 0, end: 40 },
  ]);
});

test("REQ-VIW-315 select all covers the whole page", () => {
  expect(selectAll(7, 2)).toEqual({ doc: 7, anchor: { page: 2, index: 0 }, focus: { page: 2, index: TEXT_END } });
});

test("REQ-VIW-316 stepping the focus crosses page edges and stops at the document ends", () => {
  const counts = [3, 2];
  const count = (p: number) => counts[p] ?? 0;
  expect(stepFocus(sel([0, 0], [0, 1]), 1, count, 2)).toEqual({ page: 0, index: 2 });
  expect(stepFocus(sel([0, 0], [0, 2]), 1, count, 2)).toEqual({ page: 1, index: 0 });
  expect(stepFocus(sel([0, 0], [1, 1]), 1, count, 2)).toEqual({ page: 1, index: 1 });
  expect(stepFocus(sel([0, 0], [0, 0]), -1, count, 2)).toEqual({ page: 0, index: 0 });
  expect(stepFocus(sel([0, 0], [1, 0]), -1, count, 2)).toEqual({ page: 0, index: 2 });
});

test("REQ-VIW-310 copied text keeps one line break between non-empty pages", () => {
  expect(joinText(["First page", "", "Second page"])).toBe("First page\nSecond page");
  expect(joinText([])).toBe("");
});
