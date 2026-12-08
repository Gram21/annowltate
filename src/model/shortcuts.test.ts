import { describe, expect, it } from "vitest";
import { commandFor, shortcutLabels, shortcutText } from "./shortcuts";
import { builtins } from "./profiles";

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
    expect(commandFor(ev("Tab", { ctrlKey: true }), true)).toBe("tab.next");
    expect(commandFor(ev("Tab", { ctrlKey: true, shiftKey: true }), false)).toBe("tab.prev");
  });
  it("leaves Cmd+H, Cmd+M and Cmd+Q to the native menu", () => {
    for (const key of ["h", "m", "q"]) {
      expect(commandFor(ev(key, { metaKey: true }), true)).toBeUndefined();
    }
  });
  it("ignores plain keys", () => {
    expect(commandFor(ev("o"), false)).toBeUndefined();
  });
  it("maps Cmd+W to tab.close on mac and Ctrl+W elsewhere", () => {
    expect(commandFor(ev("w", { metaKey: true }), true)).toBe("tab.close");
    expect(commandFor(ev("w", { ctrlKey: true }), false)).toBe("tab.close");
  });
  it("REQ-TAB-70 mod+shift+t reopens the last closed tab", () => {
    expect(commandFor(ev("T", { metaKey: true, shiftKey: true }), true)).toBe("tab.reopenClosed");
  });
});

describe("shortcutText", () => {
  it("REQ-CFG-190 names mod as Cmd on mac and Ctrl elsewhere", () => {
    expect(shortcutText("mod+o", true)).toBe("Cmd+O");
    expect(shortcutText("mod+o", false)).toBe("Ctrl+O");
  });
  it("REQ-CFG-190 keeps shift, plus, and arrow names readable", () => {
    expect(shortcutText("mod+shift+z", false)).toBe("Ctrl+Shift+Z");
    expect(shortcutText("mod++", false)).toBe("Ctrl++");
    expect(shortcutText("mod+shift+arrowup", true)).toBe("Cmd+Shift+Up");
  });
});

describe("shortcutLabels", () => {
  const reader = builtins[0]!;
  it("REQ-CFG-190 reads every key of the active profile", () => {
    expect(shortcutLabels(reader, "redo", false)).toEqual(["Ctrl+Shift+Z", "Ctrl+Y"]);
    expect(shortcutLabels({ ...reader, shortcuts: { open: ["mod+o", "mod+shift+o"] } }, "open", false)).toEqual(["Ctrl+O", "Ctrl+Shift+O"]);
  });
  it("REQ-CFG-190 reflects a customised shortcut", () => {
    const custom = { ...reader, shortcuts: { ...reader.shortcuts, open: ["mod+j"] } };
    expect(shortcutLabels(custom, "open", false)).toEqual(["Ctrl+J"]);
  });
  it("REQ-CFG-190 returns nothing for a command without a shortcut", () => {
    expect(shortcutLabels(reader, "outline", false)).toEqual([]);
    expect(shortcutLabels({ ...reader, shortcuts: { open: [] } }, "open", false)).toEqual([]);
  });
});
