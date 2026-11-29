import { expect, test } from "vitest";
import de from "./de.json";
import en from "./en.json";

const placeholders = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort();

test("REQ-CFG-40 REQ-CFG-80 locales are complete and consistent with English", () => {
  expect(Object.keys(de).sort()).toEqual(Object.keys(en).sort());
  for (const [k, v] of Object.entries(de)) {
    expect(v.trim(), k).not.toBe("");
    expect(placeholders(v), k).toEqual(placeholders((en as Record<string, string>)[k]!));
  }
});
