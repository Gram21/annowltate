import { expect, test } from "vitest";
import { nextTheme, parseTheme } from "./theme";

test("REQ-CFG-10 theme cycles through system, light and dark", () => {
  expect(nextTheme("system")).toBe("light");
  expect(nextTheme("light")).toBe("dark");
  expect(nextTheme("dark")).toBe("system");
});
test("unknown stored theme falls back to system", () => {
  expect(parseTheme("blue")).toBe("system");
  expect(parseTheme(null)).toBe("system");
  expect(parseTheme("dark")).toBe("dark");
});
