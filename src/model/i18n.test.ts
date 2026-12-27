import { expect, test } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { catalogs, format, formatDate, formatNumber, hasKey, languages, resolveLocale, translate } from "./i18n";

test("REQ-CFG-50 a supported operating system language is used and others fall back to English", () => {
  expect(translate("de-DE", "cmd.open")).toBe(de["cmd.open"]);
  expect(translate("en-US", "cmd.open")).toBe(en["cmd.open"]);
  expect(translate("fr-FR", "cmd.open")).toBe(en["cmd.open"]);
});

test("REQ-CFG-50 a stored language wins over the system language and an unsupported one falls back", () => {
  expect(resolveLocale("de", "en-US")).toBe("de");
  expect(resolveLocale("", "de-DE")).toBe("de-DE");
  expect(resolveLocale("xx", "fr-FR")).toBe("en");
});

const stub = { en, fr: { ...en, "cmd.open": "Ouvrir" } };

test("REQ-CFG-70 a new language needs only one catalog entry", () => {
  expect(translate("fr-FR", "cmd.open", stub)).toBe("Ouvrir");
  expect(resolveLocale("fr", "en-US", stub)).toBe("fr");
  expect(languages).toEqual(Object.keys(catalogs));
});

test("REQ-CFG-90 numbers and dates follow the interface language", () => {
  expect(formatNumber("de-DE", 1234.5)).toBe("1.234,5");
  expect(formatNumber("en-US", 1234.5)).toBe("1,234.5");
  expect(formatDate("en-US", "D:20240305")).toBe("Mar 5, 2024");
  expect(formatDate("de-DE", "D:20240305")).toBe("05.03.2024");
  expect(formatDate("en-US", "D:2020")).toBe("D:2020");
});

test("hasKey checks catalog membership and format replaces positional and named placeholders", () => {
  expect(hasKey("cmd.open")).toBe(true);
  expect(hasKey("not.a.real.key")).toBe(false);
  expect(format("en", "group.defaultName", 3)).toBe("Group 3");
  expect(format("en", "print.summary", [4, 2])).toBe(translate("en", "print.summary").replace("{}", "4").replace("{}", "2"));
  expect(format("en", "text.selected", { n: 12 })).toBe(translate("en", "text.selected").replace("{n}", "12"));
});
