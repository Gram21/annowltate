import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docRedact: vi.fn(() => Promise.resolve({ applied: true, raster_page: null as number | null })),
  docSaveAs: vi.fn(() => Promise.resolve(true)),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { cancelRedact, confirmRedact, redact, setRedactSanitize, useStore } from "./store";

beforeEach(() => {
  ipc.docRedact.mockClear();
  ipc.docSaveAs.mockClear();
  useStore.setState({ redactAsk: null, redactNotice: null, signed: {} });
});

test("REQ-PGE-240 redact asks first and does not change the document", () => {
  redact(4, 1, [0, 0, 5, 5]);
  expect(useStore.getState().redactAsk).toEqual({ doc: 4, page: 1, rect: [0, 0, 5, 5], sanitize: false });
  expect(ipc.docRedact).not.toHaveBeenCalled();
});

test("REQ-PGE-240 cancel clears the prompt", () => {
  redact(4, 1, [0, 0, 5, 5]);
  cancelRedact();
  expect(useStore.getState().redactAsk).toBeNull();
});

test("REQ-PGE-240 confirmed redact asks for a target file with a new default name", async () => {
  redact(4, 1, [0, 0, 5, 5]);
  await confirmRedact();
  expect(ipc.docSaveAs).toHaveBeenCalledWith(4, "-redacted");
});

test("REQ-PGE-300 sanitize is opt-in and passed on when selected", async () => {
  redact(4, 1, [0, 0, 5, 5]);
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenLastCalledWith(4, 1, [0, 0, 5, 5], false, false);
  redact(4, 1, [0, 0, 5, 5]);
  setRedactSanitize(true);
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenLastCalledWith(4, 1, [0, 0, 5, 5], true, false);
});

test("REQ-PGE-310 raster fallback page shows as a notice", async () => {
  ipc.docRedact.mockResolvedValueOnce({ applied: true, raster_page: 2 });
  redact(4, 2, [0, 0, 5, 5]);
  await confirmRedact();
  expect(useStore.getState().redactNotice).toBe(2);
});

test("REQ-SIG-130 confirmation for a signed document is passed on", async () => {
  useStore.setState({ signed: { 4: true } });
  redact(4, 1, [0, 0, 5, 5]);
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenCalledWith(4, 1, [0, 0, 5, 5], false, true);
});
