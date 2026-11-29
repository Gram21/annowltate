import { describe, expect, it } from "vitest";
import { commandFor } from "./shortcuts";

const ev = (key: string, o: Partial<Record<"ctrlKey" | "metaKey" | "shiftKey" | "altKey", boolean>> = {}) => ({
  key, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...o,
});

describe("commandFor", () => {
  it("uses Cmd on mac and Ctrl elsewhere", () => {
    expect(commandFor(ev("o", { metaKey: true }), true)).toBe("open");
    expect(commandFor(ev("o", { ctrlKey: true }), true)).toBeUndefined();
    expect(commandFor(ev("o", { ctrlKey: true }), false)).toBe("open");
  });
  it("accepts shifted plus for zoom in", () => {
    expect(commandFor(ev("+", { metaKey: true, shiftKey: true }), true)).toBe("zoomIn");
    expect(commandFor(ev("=", { ctrlKey: true }), false)).toBe("zoomIn");
  });
  it("cycles tabs with Ctrl+Tab on every platform", () => {
    expect(commandFor(ev("Tab", { ctrlKey: true }), true)).toBe("nextTab");
    expect(commandFor(ev("Tab", { ctrlKey: true, shiftKey: true }), false)).toBe("prevTab");
  });
  it("ignores plain keys", () => {
    expect(commandFor(ev("o"), false)).toBeUndefined();
  });
});

test("REQ-TAB-70 mod+shift+t reopens the last closed tab", () => {
  const e = { key: "T", ctrlKey: false, metaKey: true, shiftKey: true, altKey: false };
  expect(commandFor(e, true)).toBe("reopenTab");
});
