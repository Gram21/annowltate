import { describe, expect, test } from "vitest";
import { commandFor } from "./shortcuts";
import {
  activeProfile, allProfiles, bindingsOf, builtins, copyProfile, defaultSettings, deleteProfile, exportProfile, importProfile, parseSettings, saveProfile, setActive, validateProfile, type Profile,
} from "./profiles";

const custom: Profile = { name: "Mine", toolbar: [["open", "@page"]], shortcuts: { open: ["mod+o"] } };
const withCustom = () => saveProfile(defaultSettings(), custom);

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
