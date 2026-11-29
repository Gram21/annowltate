import { expect, test } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { translate } from "./i18n";

test("REQ-CFG-50 a supported operating system language is used and others fall back to English", () => {
  expect(translate("de-DE", "cmd.open")).toBe(de["cmd.open"]);
  expect(translate("en-US", "cmd.open")).toBe(en["cmd.open"]);
  expect(translate("fr-FR", "cmd.open")).toBe(en["cmd.open"]);
});
