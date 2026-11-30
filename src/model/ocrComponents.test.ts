import { expect, test } from "vitest";
import { OcrStatus, componentErrorKey, defaultSelection, downloadBytes, missingIds } from "./ocrComponents";

const c = (id: string, size: number, installed: boolean, available = true) => ({ id, version: "1", licence: "Apache-2.0", size, available, installed });
const status = OcrStatus.parse({
  engine: c("tesseract", 9_000_000, true),
  languages: [c("eng", 4_000_000, true), c("deu", 1_500_000, false), c("fra", 1_000_000, false), c("hin", 1_000_000, false, false)],
});

test("REQ-OCR-110 the status parses from the IPC shape and an absent engine is null", () => {
  expect(OcrStatus.parse({ engine: null, languages: [] })).toEqual({ engine: null, languages: [] });
  expect(() => OcrStatus.parse({ engine: null })).toThrow();
});

test("REQ-OCR-110 only missing and available components are offered for download", () => {
  expect(missingIds(status, ["deu", "fra", "hin", "eng", "tesseract"])).toEqual(["deu", "fra"]);
  expect(downloadBytes(status, ["deu", "fra", "hin"])).toBe(2_500_000);
  expect(downloadBytes(status, ["eng"])).toBe(0);
});

test("REQ-OCR-110 the default selection is the missing engine and the English and German data", () => {
  expect(defaultSelection(status)).toEqual(["deu"]);
  expect(defaultSelection(OcrStatus.parse({ engine: c("tesseract", 1, false), languages: [c("eng", 1, false)] }))).toEqual(["tesseract", "eng"]);
});

test("REQ-OCR-140 a shown error code maps to its text, unknown codes to the generic text", () => {
  expect(componentErrorKey("ocr.not_installed")).toBe("ocr.error.ocr.not_installed");
  expect(componentErrorKey("component.hash_mismatch")).toBe("ocr.error.component.hash_mismatch");
  expect(componentErrorKey("internal")).toBe("ocr.error.other");
});
