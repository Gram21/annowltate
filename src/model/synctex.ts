import en from "../locales/en.json";
import type { Key } from "./i18n";

export const noticeKey = (code: string): Key => (code in en ? (code as Key) : "synctex.other");

export const isInverseClick = (e: { ctrlKey: boolean; metaKey: boolean }, mac: boolean) => (mac ? e.metaKey : e.ctrlKey);
