export type Notice = { name: string; version: string; license: string };

export const bundledNotices: Notice[] = [
  { name: "Tesseract OCR", version: "5.5.5", license: "Apache-2.0" },
  { name: "Tesseract language data (eng, deu)", version: "tessdata_fast", license: "Apache-2.0" },
  { name: "Leptonica", version: "1.87.0", license: "BSD-2-Clause" },
  { name: "PDFium", version: "chromium/8179", license: "BSD-3-Clause" },
];
