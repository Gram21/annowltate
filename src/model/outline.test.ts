import { describe, expect, it } from "vitest";
import type { OutlineItem } from "./doc";
import { currentOutlinePath, samePath } from "./outline";

const item = (title: string, page: number | null, children: OutlineItem[] = []): OutlineItem => ({ title, page, children });

const tree = [item("A", 0, [item("A.1", 2), item("A.2", 4)]), item("B", 6, [item("B.1", 6)]), item("C", null)];

describe("REQ-VIW-300 outline entry for the current page", () => {
  it("returns null when no entry starts at or before the page", () => {
    expect(currentOutlinePath([item("A", 3)], 1)).toBeNull();
    expect(currentOutlinePath([], 0)).toBeNull();
  });

  it("picks the nested entry that owns the page", () => {
    expect(currentOutlinePath(tree, 3)).toEqual([0, 0]);
    expect(currentOutlinePath(tree, 4)).toEqual([0, 1]);
  });

  it("picks the parent entry before its first child", () => {
    expect(currentOutlinePath(tree, 1)).toEqual([0]);
  });

  it("picks the later entry when two entries share a page", () => {
    expect(currentOutlinePath(tree, 6)).toEqual([1, 0]);
  });

  it("skips entries without a destination", () => {
    expect(currentOutlinePath([item("X", null), item("Y", 2)], 9)).toEqual([1]);
  });

  it("picks the greatest destination when the outline is not in page order", () => {
    expect(currentOutlinePath([item("late", 8), item("early", 1)], 5)).toEqual([1]);
  });

  it("compares index paths by value", () => {
    expect(samePath([0, 1], [0, 1])).toBe(true);
    expect(samePath([0, 1], [0])).toBe(false);
    expect(samePath(null, [0])).toBe(false);
  });
});
