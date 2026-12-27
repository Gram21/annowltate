import { expect, test } from "vitest";
import { clampCopies, clampScale, cssPx, defaultPrintOptions, pageRule, parseRanges, printPages, printSequence, sheetGrid, sheets, type PrintOptions } from "./print";

const opts = (o: Partial<PrintOptions> = {}): PrintOptions => ({ ...defaultPrintOptions, ...o });

test("REQ-VIW-382 a page range such as 1-3,5,8- selects 0-based pages in ascending order", () => {
  expect(parseRanges("1-3,5,8-", 9)).toEqual([0, 1, 2, 4, 7, 8]);
  expect(parseRanges("-2, 2 ,4", 5)).toEqual([0, 1, 3]);
  expect(parseRanges("3,1", 3)).toEqual([0, 2]);
});

test("REQ-VIW-382 an invalid or empty page range is rejected", () => {
  expect(parseRanges("", 5)).toBeNull();
  expect(parseRanges("  ,  ", 5)).toBeNull();
  expect(parseRanges("0", 5)).toBeNull();
  expect(parseRanges("6", 5)).toBeNull();
  expect(parseRanges("4-2", 5)).toBeNull();
  expect(parseRanges("1..3", 5)).toBeNull();
  expect(parseRanges("a", 5)).toBeNull();
});

test("REQ-VIW-383 the page source selects all, current, selected, or range pages", () => {
  expect(printPages(opts(), 3, [], 1)).toEqual([0, 1, 2]);
  expect(printPages(opts({ source: "current" }), 3, [0, 2], 1)).toEqual([1]);
  expect(printPages(opts({ source: "selected" }), 5, [4, 2], 0)).toEqual([2, 4]);
  expect(printPages(opts({ source: "selected" }), 5, [], 3)).toEqual([3]);
  expect(printPages(opts({ source: "range", range: "2-3" }), 5, [], 0)).toEqual([1, 2]);
  expect(printPages(opts({ source: "range", range: "x" }), 5, [], 0)).toEqual([]);
});

test("REQ-VIW-383 odd and even parity use 1-based page numbers and reverse reverses the order", () => {
  expect(printPages(opts({ parity: "odd" }), 5, [], 0)).toEqual([0, 2, 4]);
  expect(printPages(opts({ parity: "even" }), 5, [], 0)).toEqual([1, 3]);
  expect(printPages(opts({ reverse: true, parity: "odd" }), 5, [], 0)).toEqual([4, 2, 0]);
});

test("REQ-VIW-384 collate repeats the whole sequence and no collate repeats each page", () => {
  expect(printSequence([0, 1], 2, true)).toEqual([0, 1, 0, 1]);
  expect(printSequence([0, 1], 2, false)).toEqual([0, 0, 1, 1]);
  expect(printSequence([0, 1], 0, true)).toEqual([0, 1]);
});

test("REQ-VIW-385 pages per sheet fill sheets in order and leave unused slots empty", () => {
  expect(sheets([0, 1, 2, 3, 4], 2)).toEqual([[0, 1], [2, 3], [4, null]]);
  expect(sheets([0, 1, 2], 4)).toEqual([[0, 1, 2, null]]);
});

test("REQ-VIW-385 the n-up grid follows the sheet orientation", () => {
  expect(sheetGrid(2, false)).toEqual({ cols: 1, rows: 2 });
  expect(sheetGrid(2, true)).toEqual({ cols: 2, rows: 1 });
  expect(sheetGrid(6, false)).toEqual({ cols: 2, rows: 3 });
  expect(sheetGrid(9, true)).toEqual({ cols: 3, rows: 3 });
});

test("REQ-VIW-386 the page rule carries orientation and margin", () => {
  expect(pageRule("landscape", "narrow")).toBe("@page { size: landscape; margin: 5mm; }");
  expect(pageRule("auto", "none")).toBe("@page { size: auto; margin: 0; }");
});

test("REQ-VIW-386 actual size and custom scale convert PDF points to CSS pixels", () => {
  expect(cssPx(72, 100)).toBe(96);
  expect(cssPx(72, 50)).toBe(48);
});

test("clampCopies and clampScale keep inputs in valid bounds", () => {
  expect([clampCopies(0), clampCopies(-3), clampCopies(2.9), clampCopies(2000)]).toEqual([1, 1, 2, 999]);
  expect([clampScale(0), clampScale(5), clampScale(150), clampScale(999)]).toEqual([100, 10, 150, 400]);
});
