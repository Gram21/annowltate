import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docOcr: vi.fn(() => Promise.resolve(2)),
  ocrCancel: vi.fn(() => Promise.resolve()),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { cancelOcr, runOcr, useStore } from "./store";

beforeEach(() => {
  ipc.docOcr.mockClear();
  ipc.ocrCancel.mockClear();
  useStore.setState({ ocr: null });
});

test("REQ-OCR-70 progress starts at zero of the page count and clears when OCR ends", async () => {
  let finish: (n: number) => void = () => undefined;
  ipc.docOcr.mockReturnValueOnce(new Promise<number>((r) => (finish = r)));
  runOcr(3, 4);
  expect(useStore.getState().ocr).toEqual({ done: 0, total: 4 });
  expect(ipc.docOcr).toHaveBeenCalledWith(3, [0, 1, 2, 3], ["eng", "deu"]);
  finish(4);
  await vi.waitFor(() => expect(useStore.getState().ocr).toBeNull());
});

test("REQ-OCR-70 cancel is sent to the backend", () => {
  cancelOcr();
  expect(ipc.ocrCancel).toHaveBeenCalledTimes(1);
});
