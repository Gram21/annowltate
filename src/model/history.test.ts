import { expect, test } from "vitest";
import { emptyHistory, goBack, goForward, jump } from "./history";

test("REQ-VIW-290 back and forward walk the jump history", () => {
  const h1 = jump(emptyHistory, 0, 2);
  const h2 = jump(h1, 2, 5);
  const b = goBack(h2, 5)!;
  expect(b.page).toBe(2);
  const f = goForward(b.h, 2)!;
  expect(f.page).toBe(5);
  expect(goForward(f.h, 5)).toBeUndefined();
  expect(goBack(emptyHistory, 0)).toBeUndefined();
});

test("REQ-VIW-290 a new jump clears forward and a jump to the same page is ignored", () => {
  const b = goBack(jump(emptyHistory, 0, 2), 2)!;
  expect(jump(b.h, 0, 7).forward).toEqual([]);
  expect(jump(emptyHistory, 3, 3)).toBe(emptyHistory);
});
