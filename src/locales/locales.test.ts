import { expect, test } from "vitest";
import de from "./de.json";
import en from "./en.json";

const english = en as Record<string, string>;
const german = de as Record<string, string>;

const placeholders = (s: string) => (s.match(/\{\w*\}/g) ?? []).sort();

const sameInGerman = new Set(["annowltate", "XMP", "OCR", "JavaScript", "PDF/A-2b", "Hindi", "Ellipse", "Polygon", "Version", "Tabs", "Name (A–Z)", "Name (Z–A)", "Updates", "Details"]);

test("REQ-CFG-40 REQ-CFG-80 locales are complete and consistent with English", () => {
  expect(Object.keys(german).sort()).toEqual(Object.keys(english).sort());
  for (const [k, v] of Object.entries(german)) {
    expect(v.trim(), k).not.toBe("");
    expect(placeholders(v), k).toEqual(placeholders(english[k]!));
  }
});

test("REQ-CFG-80 no English value is empty", () => {
  for (const [k, v] of Object.entries(english)) expect(v.trim(), k).not.toBe("");
});

test("REQ-CFG-80 German copies English only for allowlisted terms", () => {
  for (const [k, v] of Object.entries(german)) {
    if (v === english[k]) expect(sameInGerman.has(v), k).toBe(true);
  }
});
