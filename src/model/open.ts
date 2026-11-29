import en from "../locales/en.json";
import type { Key } from "./i18n";

export const openReasonKey = (code: string): Key => (`open.${code}` in en ? (`open.${code}` as Key) : "open.other");
