import { expect, test } from "vitest";
import { commands, defaultMenu } from "./commands";
import { idleState, IDLE_MS, presentKey, wheelDirection, WHEEL_GAP_MS, type Shown } from "./presentation";

const at = (current: number, extra: Partial<Shown> = {}): Shown => ({ count: 5, current, buffer: "", blank: null, ...extra });

test("REQ-VIW-212 Escape leaves presentation mode and nothing else does", () => {
  expect(presentKey("Escape", false, at(2)).exit).toBe(true);
  expect(presentKey("Enter", false, at(2)).exit).toBeUndefined();
});

test("REQ-VIW-215 arrows, Space, Page keys, Home and End move to the matching page and stop at the ends", () => {
  expect(presentKey("ArrowRight", false, at(2)).page).toBe(3);
  expect(presentKey("ArrowDown", false, at(2)).page).toBe(3);
  expect(presentKey("PageDown", false, at(2)).page).toBe(3);
  expect(presentKey(" ", false, at(2)).page).toBe(3);
  expect(presentKey("ArrowLeft", false, at(2)).page).toBe(1);
  expect(presentKey("ArrowUp", false, at(2)).page).toBe(1);
  expect(presentKey("PageUp", false, at(2)).page).toBe(1);
  expect(presentKey(" ", true, at(2)).page).toBe(1);
  expect(presentKey("Home", false, at(2)).page).toBe(0);
  expect(presentKey("End", false, at(2)).page).toBe(4);
  expect(presentKey("ArrowRight", false, at(4)).page).toBe(4);
  expect(presentKey("ArrowLeft", false, at(0)).page).toBe(0);
});

test("REQ-VIW-216 typed digits build a page number that Enter applies, clamped to the document", () => {
  let s = at(0);
  for (const d of ["1", "2"]) {
    const step = presentKey(d, false, s);
    expect(step.handled).toBe(true);
    s = { ...s, buffer: step.buffer };
  }
  expect(s.buffer).toBe("12");
  const go = presentKey("Enter", false, s);
  expect(go.page).toBe(4);
  expect(go.buffer).toBe("");
  expect(presentKey("Enter", false, at(0, { buffer: "99" })).page).toBe(4);
  expect(presentKey("Enter", false, at(3, { buffer: "0" })).page).toBe(0);
});

test("REQ-VIW-216 Enter without digits is not handled and digits are capped", () => {
  expect(presentKey("Enter", false, at(1)).handled).toBe(false);
  expect(presentKey("1", false, at(1, { buffer: "123456" })).buffer).toBe("234561");
});

test("REQ-VIW-218 B and W show a blank screen, and the next key only removes it", () => {
  expect(presentKey("b", false, at(1)).blank).toBe("black");
  expect(presentKey("W", true, at(1)).blank).toBe("white");
  const blank = presentKey("b", false, at(1));
  const next = presentKey("ArrowRight", false, at(1, { blank: blank.blank }));
  expect(next.blank).toBeNull();
  expect(next.page).toBeUndefined();
});

test("REQ-VIW-217 the pointer is hidden after IDLE_MS without movement", () => {
  expect(idleState(1000, 1000 + IDLE_MS - 1)).toEqual({ hidden: false, recheckIn: 1 });
  expect(idleState(1000, 1000 + IDLE_MS)).toEqual({ hidden: true, recheckIn: 0 });
  expect(idleState(1000, 500).hidden).toBe(false);
});

test("REQ-VIW-215 a wheel gesture moves one page, and trackpad bursts are dropped", () => {
  expect(wheelDirection(12, 5000, 0)).toBe(1);
  expect(wheelDirection(-3, 5000, 0)).toBe(-1);
  expect(wheelDirection(0, 5000, 0)).toBe(0);
  expect(wheelDirection(12, 5000 + WHEEL_GAP_MS - 1, 5000)).toBe(0);
  expect(wheelDirection(12, 5000 + WHEEL_GAP_MS, 5000)).toBe(1);
});

test("REQ-VIW-212 the presentation command has a shortcut and sits in the View menu", () => {
  expect(commands["presentation"]?.keys).toEqual(["mod+shift+p"]);
  expect(defaultMenu["view"]).toContain("presentation");
});
