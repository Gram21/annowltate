import { expect, test } from "vitest";
import { pageText, resolvePage } from "./labels";

const labels = ["i", "ii", "A-1", ""];

test("REQ-VIW-220 shows the label, else the page number", () => {
  expect(pageText(labels, 0)).toBe("i");
  expect(pageText(labels, 3)).toBe("4");
  expect(pageText([], 1)).toBe("2");
});
test("REQ-VIW-230 goes to a page by label, else by page number", () => {
  expect(resolvePage("A-1", labels, 4)).toBe(2);
  expect(resolvePage(" ii ", labels, 4)).toBe(1);
  expect(resolvePage("4", labels, 4)).toBe(3);
  expect(resolvePage("9", labels, 4)).toBeUndefined();
  expect(resolvePage("x", labels, 4)).toBeUndefined();
});
