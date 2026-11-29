import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docRedact: vi.fn(() => Promise.resolve({ applied: true, raster_page: null as number | null })),
  docSaveAs: vi.fn(() => Promise.resolve(true)),
  docTextRects: vi.fn(() => Promise.resolve([[1, 2, 3, 4], [1, 8, 5, 4]] as [number, number, number, number][])),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { cancelRedact, clearMarks, confirmRedact, markArea, markText, removeMark, run, setRedactSanitize, useStore } from "./store";

const box: [number, number, number, number] = [0, 0, 5, 5];

beforeEach(() => {
  ipc.docRedact.mockClear();
  ipc.docSaveAs.mockClear();
  useStore.setState({ active: 4, redactMarks: {}, redactAsk: null, redactNotice: null, signed: {}, find: null, findOpen: false, tool: null });
});

test("REQ-PGE-200 an area drag adds a mark and does not change the document", () => {
  run("redact");
  expect(useStore.getState().tool).toBe("redact");
  markArea(4, 1, box);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 1, rect: box }]);
  expect(ipc.docRedact).not.toHaveBeenCalled();
});

test("REQ-PGE-210 a text drag adds one mark per text selection rect", async () => {
  run("redact.markText");
  expect(useStore.getState().tool).toBe("redact.markText");
  await markText(4, 2, [0, 0, 50, 50]);
  expect(ipc.docTextRects).toHaveBeenCalledWith(4, 2, [0, 0, 50, 50]);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 2, rect: [1, 2, 3, 4] }, { page: 2, rect: [1, 8, 5, 4] }]);
});

test("REQ-PGE-220 mark matches adds a mark for every search match in the document", () => {
  run("redact.markMatches");
  expect(useStore.getState().findOpen).toBe(true);
  expect(useStore.getState().redactMarks[4]).toBeUndefined();
  useStore.setState({ find: { doc: 4, query: "x", index: 0, hits: [{ page: 0, rects: [[1, 1, 2, 2]] }, { page: 3, rects: [[3, 3, 4, 4], [5, 5, 6, 6]] }] } });
  run("redact.markMatches");
  expect(useStore.getState().redactMarks[4]).toEqual([
    { page: 0, rect: [1, 1, 2, 2] },
    { page: 3, rect: [3, 3, 4, 4] },
    { page: 3, rect: [5, 5, 6, 6] },
  ]);
});

test("REQ-PGE-230 the user removes single marks or all marks", () => {
  markArea(4, 0, box);
  markArea(4, 1, [1, 1, 5, 5]);
  removeMark(4, 0);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 1, rect: [1, 1, 5, 5] }]);
  clearMarks(4);
  expect(useStore.getState().redactMarks[4]).toBeUndefined();
});

test("REQ-PGE-240 apply asks first and does not change the document", () => {
  run("redact.apply");
  expect(useStore.getState().redactAsk).toBeNull();
  markArea(4, 1, box);
  run("redact.apply");
  expect(useStore.getState().redactAsk).toEqual({ doc: 4, sanitize: false });
  expect(ipc.docRedact).not.toHaveBeenCalled();
});

test("REQ-PGE-240 cancel clears the prompt and keeps the marks", () => {
  markArea(4, 1, box);
  run("redact.apply");
  cancelRedact();
  expect(useStore.getState().redactAsk).toBeNull();
  expect(useStore.getState().redactMarks[4]).toHaveLength(1);
});

test("REQ-PGE-240 confirmed redact applies each page once and asks for a target file with a new default name", async () => {
  markArea(4, 2, [9, 9, 1, 1]);
  markArea(4, 0, box);
  markArea(4, 2, [7, 7, 1, 1]);
  run("redact.apply");
  await confirmRedact();
  expect(ipc.docRedact.mock.calls).toEqual([
    [4, 0, [box], false, false],
    [4, 2, [[9, 9, 1, 1], [7, 7, 1, 1]], false, false],
  ]);
  expect(ipc.docSaveAs).toHaveBeenCalledWith(4, "-redacted");
  expect(useStore.getState().redactMarks[4]).toBeUndefined();
});

test("REQ-PGE-300 sanitize is opt-in and passed on when selected", async () => {
  markArea(4, 1, box);
  run("redact.apply");
  setRedactSanitize(true);
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenLastCalledWith(4, 1, [box], true, false);
});

test("REQ-PGE-310 raster fallback pages show as a notice", async () => {
  ipc.docRedact.mockResolvedValueOnce({ applied: true, raster_page: 2 });
  markArea(4, 2, box);
  run("redact.apply");
  await confirmRedact();
  expect(useStore.getState().redactNotice).toEqual([2]);
});

test("REQ-SIG-130 confirmation for a signed document is passed on", async () => {
  useStore.setState({ signed: { 4: true } });
  markArea(4, 1, box);
  run("redact.apply");
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenCalledWith(4, 1, [box], false, true);
});
