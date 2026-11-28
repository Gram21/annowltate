import en from "../locales/en.json";
import de from "../locales/de.json";

export type Key = keyof typeof en;
const catalogs: Record<string, Record<string, string>> = { en, de };

export function translate(locale: string, key: Key): string {
  const lang = locale.split("-")[0] ?? "en";
  return catalogs[lang]?.[key] ?? en[key];
}
