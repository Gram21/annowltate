import { expect, test } from "vitest";
import { addTab, closeTab, emptyTabs } from "./tabs";

test("closing active tab activates neighbour, last close clears", () => {
  let s = addTab(addTab(emptyTabs, { id: 1, title: "a" }), { id: 2, title: "b" });
  expect(s.active).toBe(2);
  s = closeTab(s, 2);
  expect(s.active).toBe(1);
  s = closeTab(s, 1);
  expect(s.active).toBeNull();
});
