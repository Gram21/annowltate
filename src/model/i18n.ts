import en from "../locales/en.json";
import de from "../locales/de.json";

export type Key = keyof typeof en;
export type Catalogs = Record<string, Record<string, string>>;
// REQ-CFG-40
export const catalogs: Catalogs = { en, de };
export const languages = Object.keys(catalogs);

const langOf = (locale: string) => locale.split("-")[0] ?? "en";

export function translate(locale: string, key: Key, source: Catalogs = catalogs): string {
  return source[langOf(locale)]?.[key] ?? en[key];
}

export function resolveLocale(stored: string, system: string, source: Catalogs = catalogs): string {
  if (stored && langOf(stored) in source) return stored;
  return langOf(system) in source ? system : "en";
}

const intlLocale = (locale: string, source: Catalogs) => (langOf(locale) in source ? locale : "en");

export const formatNumber = (locale: string, n: number, source: Catalogs = catalogs) =>
  new Intl.NumberFormat(intlLocale(locale, source), { maximumFractionDigits: 2 }).format(n);

export function formatDate(locale: string, pdfDate: string, source: Catalogs = catalogs): string {
  const m = /^D:(\d{4})(\d{2})(\d{2})(?:(\d{2})(\d{2})(\d{2}))?/.exec(pdfDate);
  if (!m) return pdfDate;
  const [y, mo, d, h, mi, s] = m.slice(1).map((v) => (v === undefined ? undefined : Number(v)));
  const date = new Date(Date.UTC(y!, mo! - 1, d!, h ?? 0, mi ?? 0, s ?? 0));
  if (Number.isNaN(date.getTime())) return pdfDate;
  return new Intl.DateTimeFormat(intlLocale(locale, source), { dateStyle: "medium", ...(h === undefined ? {} : { timeStyle: "short" }), timeZone: "UTC" }).format(date);
}
