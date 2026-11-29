import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docOcr: vi.fn(() => Promise.resolve(2)),
  ocrCancel: vi.fn(() => Promise.resolve()),
  ocrLanguages: vi.fn(() => Promise.resolve(["deu", "eng", "fra"])),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { allPages, cancelOcr, openOcrAsk, runOcr, useStore } from "./store";

beforeEach(() => {
  ipc.docOcr.mockClear();
  ipc.ocrCancel.mockClear();
  useStore.setState({ ocr: null, ocrAsk: null });
});

test("REQ-OCR-70 progress starts at zero of the page count and clears when OCR ends", async () => {
  let finish: (n: number) => void = () => undefined;
  ipc.docOcr.mockReturnValueOnce(new Promise<number>((r) => (finish = r)));
  runOcr(3, allPages(4), ["eng", "deu"], false);
  expect(useStore.getState().ocr).toEqual({ done: 0, total: 4 });
  expect(ipc.docOcr).toHaveBeenCalledWith(3, [0, 1, 2, 3], ["eng", "deu"], false);
  finish(4);
  await vi.waitFor(() => expect(useStore.getState().ocr).toBeNull());
});

test("REQ-OCR-70 cancel is sent to the backend", () => {
  cancelOcr();
  expect(ipc.ocrCancel).toHaveBeenCalledTimes(1);
});

test("REQ-OCR-10 OCR runs on the selected pages only", () => {
  runOcr(3, [1, 5], ["eng"], false);
  expect(ipc.docOcr).toHaveBeenCalledWith(3, [1, 5], ["eng"], false);
  expect(useStore.getState().ocr).toEqual({ done: 0, total: 2 });
});

test("REQ-OCR-40 the language choice offers the bundled languages and starts with English and German", async () => {
  openOcrAsk(3);
  await vi.waitFor(() => expect(useStore.getState().ocrAsk).not.toBeNull());
  expect(useStore.getState().ocrAsk).toEqual({ doc: 3, available: ["deu", "eng", "fra"], langs: ["deu", "eng"], force: false });
});

test("REQ-OCR-60 the force option is sent to the backend", () => {
  runOcr(3, [0], ["eng"], true);
  expect(ipc.docOcr).toHaveBeenCalledWith(3, [0], ["eng"], true);
});
