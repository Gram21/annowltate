import { z } from "zod";
import en from "../locales/en.json";
import { formatNumber, type Key } from "./i18n";

export const ENGINE_ID = "tesseract";

export const ComponentState = z.object({
  id: z.string(),
  version: z.string(),
  licence: z.string(),
  size: z.number(),
  available: z.boolean(),
  installed: z.boolean(),
});
export type ComponentState = z.infer<typeof ComponentState>;

export const OcrStatus = z.object({
  engine: ComponentState.nullable(),
  languages: z.array(ComponentState),
});
export type OcrStatus = z.infer<typeof OcrStatus>;

export const componentErrorKey = (code: string): Key => (`ocr.error.${code}` in en ? (`ocr.error.${code}` as Key) : "ocr.error.other");

export const languageKey = (id: string): Key | undefined => (`ocr.lang.${id}` in en ? (`ocr.lang.${id}` as Key) : undefined);

export const allComponents = (s: OcrStatus): ComponentState[] => (s.engine ? [s.engine, ...s.languages] : s.languages);

export const missingIds = (s: OcrStatus, ids: string[]): string[] =>
  allComponents(s)
    .filter((c) => c.available && !c.installed && ids.includes(c.id))
    .map((c) => c.id);

export const downloadBytes = (s: OcrStatus, ids: string[]): number => {
  const missing = missingIds(s, ids);
  return allComponents(s)
    .filter((c) => missing.includes(c.id))
    .reduce((sum, c) => sum + c.size, 0);
};

export const defaultSelection = (s: OcrStatus): string[] => missingIds(s, [ENGINE_ID, "eng", "deu"]);

export const formatMegabytes = (locale: string, bytes: number): string => `${formatNumber(locale, bytes / 1_000_000)} MB`;
