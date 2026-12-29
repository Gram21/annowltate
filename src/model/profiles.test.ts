import { describe, expect, test } from "vitest";
import { commandFor } from "./shortcuts";
import { defaultMenu } from "./commands";
import {
  activeProfile, addIn, allProfiles, bindingsOf, builtins, clampSettle, copyProfile, defaultSettings, deleteProfile, exportProfile, hexToRgb, importProfile, menuOf, moveIn, parseSettings, removeIn, saveProfile, setActive, shortcutConflicts, shortcutOf, validateProfile, type Profile,
} from "./profiles";

const custom: Profile = { name: "Mine", toolbar: [["open", "@page"]], shortcuts: { open: ["mod+o"] } };
const withCustom = () => saveProfile(defaultSettings(), custom);

test("REQ-CFG-110 menuOf shows the profile entries per menu and drops empty menus", () => {
  const p = { ...builtins[0]!, menu: { file: ["save"], edit: [] } };
  expect(menuOf(p)).toEqual([["file", ["save"]], ["view", defaultMenu.view], ["tab", defaultMenu.tab], ["tools", defaultMenu.tools], ["settings", defaultMenu.settings], ["help", defaultMenu.help]]);
});

test("REQ-CFG-110 menuOf keeps separators between items only", () => {
  const p = { ...builtins[0]!, menu: { file: ["-", "open", "-", "-", "save", "-"], edit: ["-"] } };
  expect(menuOf(p)[0]).toEqual(["file", ["open", "-", "save"]]);
  expect(menuOf(p).map(([m]) => m)).not.toContain("edit");
});

test("REQ-CFG-120 shortcut conflicts name every command sharing a key", () => {
  const p = { ...custom, shortcuts: { open: ["mod+s"], save: ["mod+s"], "file.print": ["mod+p"] } };
  expect(shortcutConflicts(p)).toEqual([{ key: "mod+s", ids: ["open", "save"] }]);
  expect(shortcutConflicts(custom)).toEqual([]);
  expect(() => validateProfile(p)).toThrow("assigned twice");
});

test("REQ-CFG-120 shortcutOf records the same key format that commandFor reads", () => {
  const e = { key: "S", ctrlKey: true, metaKey: false, shiftKey: true, altKey: false };
  expect(shortcutOf(e, false)).toBe("mod+shift+s");
  expect(shortcutOf({ ...e, key: "Shift" }, false)).toBeUndefined();
  expect(shortcutOf({ ...e, ctrlKey: false }, false)).toBeUndefined();
  expect(shortcutOf({ ...e, ctrlKey: false, metaKey: true }, true)).toBe("mod+shift+s");
});

test("REQ-VIW-190 spread.coverPage defaults off, persists and survives profile deletion", () => {
  expect(defaultSettings().coverPage).toBe(false);
  const on = { ...withCustom(), coverPage: true };
  expect(parseSettings(JSON.stringify(on)).coverPage).toBe(true);
  expect(parseSettings(JSON.stringify({ active: "Reader", custom: [] })).coverPage).toBe(false);
  expect(deleteProfile(on, "Mine").coverPage).toBe(true);
});

test("REQ-PGE-280 the redaction fill color defaults to black, persists and falls back when invalid", () => {
  expect(defaultSettings().redactFill).toBe("#000000");
  const red = { ...withCustom(), redactFill: "#ff0000" };
  expect(parseSettings(JSON.stringify(red)).redactFill).toBe("#ff0000");
  expect(parseSettings(JSON.stringify({ active: "Reader", custom: [] })).redactFill).toBe("#000000");
  expect(parseSettings(JSON.stringify({ ...red, redactFill: "red" })).redactFill).toBe("#000000");
  expect(hexToRgb("#ff8000")).toEqual([255, 128, 0]);
});

test("REQ-PLT-60 update_check defaults on and persists when the user turns it off", () => {
  expect(defaultSettings().update_check).toBe(true);
  expect(parseSettings(JSON.stringify({ active: "Reader", custom: [] })).update_check).toBe(true);
  const off = { ...withCustom(), update_check: false };
  expect(parseSettings(JSON.stringify(off)).update_check).toBe(false);
  expect(deleteProfile(off, "Mine").update_check).toBe(false);
});

test("REQ-PLT-50 skippedVersion defaults unset, persists and survives profile deletion", () => {
  expect(defaultSettings().skippedVersion).toBeUndefined();
  expect(parseSettings(JSON.stringify({ active: "Reader", custom: [] })).skippedVersion).toBeUndefined();
  const skipped = { ...withCustom(), skippedVersion: "0.8.0" };
  expect(parseSettings(JSON.stringify(skipped)).skippedVersion).toBe("0.8.0");
  expect(deleteProfile(skipped, "Mine").skippedVersion).toBe("0.8.0");
  expect(parseSettings(JSON.stringify({ ...skipped, skippedVersion: 123 })).skippedVersion).toBeUndefined();
});

test("REQ-VIW-390 the page minimap defaults off and persists when the user turns it on", () => {
  expect(defaultSettings().minimap).toBe(false);
  expect(parseSettings(JSON.stringify({ active: "Reader", custom: [] })).minimap).toBe(false);
  const on = { ...withCustom(), minimap: true };
  expect(parseSettings(JSON.stringify(on)).minimap).toBe(true);
  expect(deleteProfile(on, "Mine").minimap).toBe(true);
});

test("REQ-ANN-11 the comment after marking defaults on and persists when the user turns it off", () => {
  expect(defaultSettings().commentOnMark).toBe(true);
  expect(parseSettings(JSON.stringify({ active: "Reader", custom: [] })).commentOnMark).toBe(true);
  expect(parseSettings(JSON.stringify({ ...withCustom(), commentOnMark: false })).commentOnMark).toBe(false);
});

test("REQ-CFG-125stored profiles with renamed command ids keep their entries", () => {
  const legacy = {
    name: "Old",
    toolbar: [["print", "closeTab"]],
    shortcuts: { reopenTab: ["mod+shift+t"] },
    ribbon: { annotate: [["print"]] },
    menu: { file: ["print", "closeTab"] },
  };
  const s = parseSettings(JSON.stringify({ active: "Old", custom: [legacy] }));
  expect(s.custom).toEqual([{
    name: "Old",
    toolbar: [["file.print", "tab.close"]],
    shortcuts: { "tab.reopenClosed": ["mod+shift+t"] },
    ribbon: { annotate: [["file.print"]] },
    menu: { file: ["file.print", "tab.close"] },
  }]);
});

test("clampSettle bounds settle delay to 100..5000 with default 300", () => {
  expect(clampSettle(0)).toBe(300);
  expect(clampSettle(NaN)).toBe(300);
  expect(clampSettle(20)).toBe(100);
  expect(clampSettle(9000)).toBe(5000);
  expect(clampSettle(450.4)).toBe(450);
});

test("REQ-CFG-100 REQ-CFG-110 move, hide and add entries in a group", () => {
  const groups = [["open", "save"], ["undo"]];
  expect(moveIn(groups, 0, 1, -1)).toEqual([["save", "open"], ["undo"]]);
  expect(moveIn(groups, 0, 0, -1)).toEqual(groups);
  expect(removeIn(groups, 0, 0)).toEqual([["save"], ["undo"]]);
  expect(addIn(groups, 1, "redo")).toEqual([["open", "save"], ["undo", "redo"]]);
});

test("REQ-CFG-100 REQ-CFG-110 REQ-CFG-160 layout keys for ribbon and menu are validated", () => {
  expect(validateProfile({ ...custom, ribbon: { annotate: [["highlight"]] } }).ribbon).toEqual({ annotate: [["highlight"]] });
  expect(() => validateProfile({ ...custom, ribbon: { nope: [["highlight"]] } })).toThrow("unknown ribbon tab");
  expect(() => validateProfile({ ...custom, ribbon: { annotate: [["nope"]] } })).toThrow("unknown command: nope");
  expect(() => validateProfile({ ...custom, menu: { nope: ["open"] } })).toThrow("unknown menu");
  expect(() => validateProfile({ ...custom, menu: { file: ["nope"] } })).toThrow("unknown command: nope");
});


describe("profiles", () => {
  test("REQ-CFG-140 built-in profiles Reader, Annotate and Edit are read-only", () => {
    expect(builtins.map((p) => p.name)).toEqual(["Reader", "Annotate", "Edit"]);
    expect(() => saveProfile(defaultSettings(), { ...builtins[1]!, toolbar: [] })).toThrow();
    expect(() => deleteProfile(defaultSettings(), "Edit")).toThrow();
    const copied = copyProfile(defaultSettings(), "Edit", "Edit copy");
    expect(allProfiles(copied).map((p) => p.name)).toContain("Edit copy");
  });

  test("REQ-CFG-130 several profiles and switching the active one", () => {
    const s = setActive(withCustom(), "Mine");
    expect(activeProfile(s).name).toBe("Mine");
    expect(() => setActive(s, "Missing")).toThrow();
    expect(activeProfile(deleteProfile(s, "Mine")).name).toBe("Reader");
  });

  test("REQ-CFG-150 export and import round-trip a profile", () => {
    const imported = importProfile(defaultSettings(), exportProfile(custom));
    expect(activeProfile(setActive(imported, "Mine"))).toEqual(custom);
  });

  test("REQ-CFG-160 reject unknown commands, shared shortcuts and extra fields", () => {
    expect(() => validateProfile({ ...custom, toolbar: [["nope"]] })).toThrow("unknown command: nope");
    expect(() => validateProfile({ ...custom, shortcuts: { nope: ["mod+x"] } })).toThrow();
    expect(() => validateProfile({ ...custom, shortcuts: { open: ["mod+s"], save: ["mod+s"] } })).toThrow("assigned twice");
    expect(() => validateProfile({ ...custom, extra: 1 })).toThrow();
    expect(() => validateProfile({ name: "", toolbar: [], shortcuts: {} })).toThrow();
    expect(() => importProfile(defaultSettings(), "{not json")).toThrow();
  });

  test("REQ-CFG-160 a rejected import keeps the active profile", () => {
    const s = setActive(withCustom(), "Mine");
    expect(() => importProfile(s, JSON.stringify({ ...custom, toolbar: [["nope"]] }))).toThrow();
    expect(activeProfile(s).name).toBe("Mine");
  });

  test("REQ-CFG-160 stored invalid custom profiles are dropped on load", () => {
    const raw = JSON.stringify({ active: "Bad", custom: [{ ...custom, toolbar: [["nope"]] }, custom] });
    const s = parseSettings(raw);
    expect(s.custom).toEqual([custom]);
    expect(s.active).toBe("Reader");
  });

  test("REQ-CFG-120 a custom shortcut replaces the default binding", () => {
    const bindings = bindingsOf(custom);
    const e = { key: "o", ctrlKey: true, metaKey: false, shiftKey: false, altKey: false };
    expect(commandFor(e, false, bindings)).toBe("open");
    expect(commandFor({ ...e, key: "s" }, false, bindings)).toBeUndefined();
  });

  test("REQ-CFG-170 reset restores defaults and REQ-CFG-180 settings survive a reload", () => {
    const s = setActive(withCustom(), "Mine");
    expect(parseSettings(JSON.stringify(s))).toEqual(s);
    expect(parseSettings(null)).toEqual(defaultSettings());
    expect(defaultSettings().custom).toEqual([]);
  });
});
