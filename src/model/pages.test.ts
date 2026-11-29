import { expect, test } from "vitest";
import { dropSlot, moveSlot, pick, splitEvery, splitGroups, target } from "./pages";

test("REQ-PGE-10 click selects one, ctrl toggles, shift selects a range", () => {
  let s = pick({ pages: [], anchor: 0 }, 2, { toggle: false, range: false });
  expect(s.pages).toEqual([2]);
  s = pick(s, 5, { toggle: true, range: false });
  expect(s.pages).toEqual([2, 5]);
  s = pick(s, 5, { toggle: true, range: false });
  expect(s.pages).toEqual([2]);
  s = pick(s, 4, { toggle: false, range: true });
  expect(s.pages).toEqual([4, 5]);
});

test("REQ-PGE-10 actions fall back to the current page", () => {
  expect(target([], 3)).toEqual([3]);
  expect(target([1, 2], 3)).toEqual([1, 2]);
});

test("REQ-PGE-20 drop slot counts only the pages that stay", () => {
  expect(dropSlot([1], 4)).toBe(3);
  expect(dropSlot([1, 2], 0)).toBe(0);
});

test("REQ-PGE-80 split starts a part at each selected page", () => {
  expect(splitGroups(5, [2, 4])).toEqual([[0, 1], [2, 3], [4]]);
  expect(splitGroups(3, [])).toEqual([[0], [1], [2]]);
});

test("REQ-VIW-380 print selection lists the selected pages, else the current page", () => {
  expect(target([1, 3], 0)).toEqual([1, 3]);
  expect(target([], 4)).toEqual([4]);
});

test("REQ-PGE-30 the target position clamps to the pages that stay", () => {
  expect(moveSlot(10, 2, 4)).toBe(3);
  expect(moveSlot(10, 2, 99)).toBe(8);
  expect(moveSlot(10, 2, 0)).toBe(0);
});

test("REQ-PGE-90 split every N pages makes one block per N pages and a shorter last block", () => {
  expect(splitEvery(5, 2)).toEqual([[0, 1], [2, 3], [4]]);
  expect(splitEvery(4, 4)).toEqual([[0, 1, 2, 3]]);
  expect(splitEvery(3, 10)).toEqual([[0, 1, 2]]);
});
