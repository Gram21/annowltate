import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docRedact: vi.fn((_doc: number, _pages: unknown, _sanitize: boolean, _confirmed: boolean) => Promise.resolve({ raster_pages: [] as number[] })),
  docSaveAs: vi.fn(() => Promise.resolve(true)),
  docClose: vi.fn(() => Promise.resolve(true)),
  docSetView: vi.fn(() => Promise.resolve()),
  docTextRects: vi.fn(() => Promise.resolve([[1, 2, 3, 4], [1, 8, 5, 4]] as [number, number, number, number][])),
  docPageEdit: vi.fn(() => Promise.resolve()),
  docPagesDelete: vi.fn(() => Promise.resolve()),
  docPagesMove: vi.fn(() => Promise.resolve()),
  docPagesInsertBlank: vi.fn(() => Promise.resolve()),
  docUndo: vi.fn(() => Promise.resolve()),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { defaultSettings } from "../model/profiles";
import { cancelRedact, clearMarks, closeDoc, confirmRedact, markArea, markText, removeMark, run, setRedactFill, setRedactSanitize, useStore } from "./store";

const box: [number, number, number, number] = [0, 0, 5, 5];
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({
    active: 4,
    docs: { 4: { pages: [0, 1, 2, 3] } as never },
    current: 0,
    picked: { pages: [], anchor: 0 },
    redactMarks: {},
    redactAsk: null,
    redactNotice: null,
    redactError: null,
    signed: {},
    settings: defaultSettings(),
    find: null,
    findOpen: false,
    tool: null,
  });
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
  expect(useStore.getState().redactAsk).toEqual({ doc: 4, sanitize: true });
  expect(ipc.docRedact).not.toHaveBeenCalled();
});

test("REQ-PGE-240 cancel clears the prompt and keeps the marks", () => {
  markArea(4, 1, box);
  run("redact.apply");
  cancelRedact();
  expect(useStore.getState().redactAsk).toBeNull();
  expect(useStore.getState().redactMarks[4]).toHaveLength(1);
});

test("REQ-PGE-240 confirmed redact sends all pages in one call and asks for a target file with a new default name", async () => {
  markArea(4, 2, [9, 9, 1, 1]);
  markArea(4, 0, box);
  markArea(4, 2, [7, 7, 1, 1]);
  run("redact.apply");
  await confirmRedact();
  expect(ipc.docRedact.mock.calls).toEqual([
    [4, [{ page: 0, rects: [box] }, { page: 2, rects: [[9, 9, 1, 1], [7, 7, 1, 1]] }], true, false, [0, 0, 0]],
  ]);
  expect(ipc.docSaveAs).toHaveBeenCalledWith(4, "-redacted");
  expect(useStore.getState().redactMarks[4]).toBeUndefined();
});

test("REQ-PGE-240 a failed apply keeps the marks, saves nothing and shows the error", async () => {
  ipc.docRedact.mockRejectedValueOnce({ code: "pdf.invalid", detail: "bad page" });
  markArea(4, 1, box);
  run("redact.apply");
  await confirmRedact();
  expect(useStore.getState().redactMarks[4]).toHaveLength(1);
  expect(ipc.docSaveAs).not.toHaveBeenCalled();
  expect(useStore.getState().redactError).toEqual({ key: "redact.failed", detail: "bad page" });
});

test("REQ-PGE-240 a failed save shows the save error after the redaction", async () => {
  ipc.docSaveAs.mockRejectedValueOnce({ code: "io", detail: "disk full" });
  markArea(4, 1, box);
  run("redact.apply");
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenCalledTimes(1);
  expect(useStore.getState().redactError).toEqual({ key: "redact.saveFailed", detail: "disk full" });
});

test("REQ-PGE-300 sanitize is on by default and can be switched off", async () => {
  markArea(4, 1, box);
  run("redact.apply");
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenLastCalledWith(4, [{ page: 1, rects: [box] }], true, false, [0, 0, 0]);
  markArea(4, 1, box);
  run("redact.apply");
  setRedactSanitize(false);
  await confirmRedact();
  expect(ipc.docRedact).toHaveBeenLastCalledWith(4, [{ page: 1, rects: [box] }], false, false, [0, 0, 0]);
});

test("REQ-PGE-280 the fill color from settings is kept and sent with the redaction", async () => {
  setRedactFill("#ff0000");
  markArea(4, 1, box);
  run("redact.apply");
  await confirmRedact();
  expect(useStore.getState().settings.redactFill).toBe("#ff0000");
  expect(ipc.docRedact).toHaveBeenLastCalledWith(4, [{ page: 1, rects: [box] }], true, false, [255, 0, 0]);
});

test("REQ-PGE-310 raster fallback pages show as a notice", async () => {
  ipc.docRedact.mockResolvedValueOnce({ raster_pages: [2] });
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
  expect(ipc.docRedact).toHaveBeenCalledWith(4, [{ page: 1, rects: [box] }], true, true, [0, 0, 0]);
});

test("REQ-PGE-200 repeated area marks on the same rectangle add one mark", () => {
  markArea(4, 1, box);
  markArea(4, 1, box);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 1, rect: box }]);
});

test("REQ-PGE-220 repeated mark matches do not duplicate marks", () => {
  useStore.setState({ find: { doc: 4, query: "x", index: 0, hits: [{ page: 3, rects: [[3, 3, 4, 4]] }] } });
  run("redact.markMatches");
  run("redact.markMatches");
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 3, rect: [3, 3, 4, 4] }]);
});

test("REQ-PGE-230 deleting a page drops its marks and shifts later marks", async () => {
  markArea(4, 0, box);
  markArea(4, 1, [1, 1, 2, 2]);
  markArea(4, 3, [3, 3, 4, 4]);
  useStore.setState({ current: 1 });
  run("deletePage");
  await settle();
  expect(ipc.docPagesDelete).toHaveBeenCalledWith(4, [1]);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 0, rect: box }, { page: 2, rect: [3, 3, 4, 4] }]);
});

test("REQ-PGE-230 moving pages moves their marks with them", async () => {
  markArea(4, 0, box);
  markArea(4, 1, [1, 1, 2, 2]);
  useStore.getState().dropPages(3);
  await settle();
  expect(ipc.docPagesMove).toHaveBeenCalledWith(4, [0], 2);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 2, rect: box }, { page: 0, rect: [1, 1, 2, 2] }]);
});

test("REQ-PGE-230 inserting a blank page shifts later marks", async () => {
  markArea(4, 0, box);
  markArea(4, 1, [1, 1, 2, 2]);
  run("insertBlank");
  await settle();
  expect(ipc.docPagesInsertBlank).toHaveBeenCalledWith(4, 1);
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 0, rect: box }, { page: 2, rect: [1, 1, 2, 2] }]);
});

test("REQ-PGE-230 rotating a page drops the marks on that page", async () => {
  markArea(4, 0, box);
  markArea(4, 1, [1, 1, 2, 2]);
  useStore.setState({ current: 1 });
  run("rotateCw");
  await settle();
  expect(useStore.getState().redactMarks[4]).toEqual([{ page: 0, rect: box }]);
});

test("REQ-PGE-230 undo clears the marks because the page order may have changed", async () => {
  markArea(4, 0, box);
  run("undo");
  await settle();
  expect(useStore.getState().redactMarks[4]).toBeUndefined();
});

test("REQ-PGE-230 closing the document drops its marks", async () => {
  markArea(4, 0, box);
  await closeDoc(4);
  expect(useStore.getState().redactMarks[4]).toBeUndefined();
});
