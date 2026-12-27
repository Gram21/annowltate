import { beforeEach, expect, test, vi } from "vitest";
import type { OcrStatus } from "../model/ocrComponents";

const status: OcrStatus = {
  engine: { id: "tesseract", version: "5.5.5", licence: "Apache-2.0", size: 9_000_000, available: true, installed: false },
  languages: [{ id: "eng", version: "c", licence: "Apache-2.0", size: 4_000_000, available: true, installed: true }],
};

const ipc = vi.hoisted(() => ({
  docOcr: vi.fn(() => Promise.resolve(0)),
  componentsStatus: vi.fn(() => Promise.resolve(status)),
  componentsInstall: vi.fn(() => Promise.resolve()),
  componentsRemove: vi.fn(() => Promise.resolve()),
  componentsCancel: vi.fn(() => Promise.resolve()),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { installComponents, openComponents, removeComponents, runOcr, useStore } from "./store";

beforeEach(() => {
  vi.clearAllMocks();
  ipc.componentsStatus.mockResolvedValue(status);
  useStore.setState({ componentsOpen: false, components: null, componentsJob: null, componentsError: null, componentsNotice: null, ocr: null, ocrAsk: null });
});

test("REQ-OCR-140 starting OCR without the engine opens the components dialog with the reason", async () => {
  ipc.docOcr.mockRejectedValueOnce({ code: "ocr.not_installed", detail: "" });
  runOcr(3, [0], ["eng"], false);
  await vi.waitFor(() => expect(useStore.getState().componentsOpen).toBe(true));
  expect(useStore.getState().componentsNotice).toBe("ocr.not_installed");
  await vi.waitFor(() => expect(useStore.getState().components).toEqual(status));
});

test("REQ-OCR-140 a failure other than a missing component does not open the dialog", async () => {
  ipc.docOcr.mockRejectedValueOnce({ code: "pdf.invalid", detail: "" });
  runOcr(3, [0], ["eng"], false);
  await vi.waitFor(() => expect(useStore.getState().ocr).toBeNull());
  expect(useStore.getState().componentsOpen).toBe(false);
});

test("REQ-OCR-110 install sends the selected ids, clears the job and refreshes the status", async () => {
  let finish: () => void = () => undefined;
  ipc.componentsInstall.mockReturnValueOnce(new Promise<void>((r) => (finish = r)));
  installComponents(["tesseract"]);
  expect(ipc.componentsInstall).toHaveBeenCalledWith(["tesseract"]);
  expect(useStore.getState().componentsJob).toEqual({ ids: ["tesseract"], id: "tesseract", done: 0, total: 0 });
  finish();
  await vi.waitFor(() => expect(useStore.getState().componentsJob).toBeNull());
  expect(ipc.componentsStatus).toHaveBeenCalled();
});

test("REQ-OCR-120 a verification failure is shown as its code", async () => {
  ipc.componentsInstall.mockRejectedValueOnce({ code: "component.hash_mismatch", detail: "" });
  installComponents(["eng"]);
  await vi.waitFor(() => expect(useStore.getState().componentsError).toBe("component.hash_mismatch"));
});

test("REQ-OCR-110 a cancelled download is not an error", async () => {
  ipc.componentsInstall.mockRejectedValueOnce({ code: "component.cancelled", detail: "" });
  installComponents(["eng"]);
  await vi.waitFor(() => expect(useStore.getState().componentsJob).toBeNull());
  expect(useStore.getState().componentsError).toBeNull();
});

test("REQ-OCR-130 removal sends the ids and refreshes the status", async () => {
  removeComponents(["eng"]);
  expect(ipc.componentsRemove).toHaveBeenCalledWith(["eng"]);
  await vi.waitFor(() => expect(ipc.componentsStatus).toHaveBeenCalled());
});

test("REQ-OCR-140 the Tools command opens the dialog without a reason", () => {
  openComponents();
  expect(useStore.getState().componentsOpen).toBe(true);
  expect(useStore.getState().componentsNotice).toBeNull();
});

test("installComponents ignores re-entrant calls while a job is in progress", async () => {
  let finish: () => void = () => undefined;
  ipc.componentsInstall.mockReturnValueOnce(new Promise<void>((r) => (finish = r)));
  installComponents(["tesseract"]);
  installComponents(["eng"]);
  expect(ipc.componentsInstall).toHaveBeenCalledTimes(1);
  finish();
  await vi.waitFor(() => expect(useStore.getState().componentsJob).toBeNull());
});
