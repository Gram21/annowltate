import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docAnnotations: vi.fn(),
  docAnnotationContents: vi.fn(async (..._args: unknown[]) => undefined),
  markdownExport: vi.fn(async () => true),
  docMarkup: vi.fn(async (..._args: unknown[]) => undefined),
  docMarkupRects: vi.fn(async (..._args: unknown[]) => undefined),
  docTextSpan: vi.fn(async (_doc: number, _page: number, _start: number, _end: number) => ({ text: "", rects: [] as [number, number, number, number][], count: 0 })),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { commentMarkAt, markSelection, run, saveMarkComment, useStore } from "./store";

beforeEach(() => {
  ipc.docAnnotations.mockReset();
  ipc.docAnnotations.mockResolvedValue([]);
  ipc.docAnnotationContents.mockClear();
  useStore.setState({ markComment: null, settings: { ...useStore.getState().settings, commentOnMark: true } });
  ipc.markdownExport.mockClear();
  ipc.docMarkup.mockClear();
});

test("REQ-ANN-140 annot.exportMarkdown saves the Markdown of the active document", async () => {
  useStore.setState({ active: 7, locale: "en" });
  ipc.docAnnotations.mockResolvedValue([{ page: 0, index: 0, kind: "Highlight", contents: "why?", author: "", editable: false, rect: [0, 0, 1, 1], color: null, covered: "quoted" }]);
  run("annot.exportMarkdown");
  await vi.waitFor(() => expect(ipc.markdownExport).toHaveBeenCalled());
  expect(ipc.docAnnotations).toHaveBeenCalledWith(7);
  expect(ipc.markdownExport).toHaveBeenCalledWith("annotations.md", "## Page 1: Highlight\n\n> quoted\n\nwhy?\n");
});

test("REQ-ANN-30 a selection over two pages sends one markup request per page in order", async () => {
  useStore.setState({ tool: "highlight", style: { rgb: null, width: 2, opacity: 1 } });
  ipc.docTextSpan.mockImplementation(async (_doc: number, page: number) => ({ text: `page ${page}`, rects: [[0, 200 + page, 10, 12]], count: 50 }));
  ipc.docMarkupRects.mockClear();
  useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 3 }, focus: { page: 1, index: 7 } } });
  await markSelection("highlight");
  expect(ipc.docTextSpan.mock.calls.map((c) => c.slice(1))).toEqual([
    [0, 3, 0x7fffffff],
    [1, 0, 7],
  ]);
  expect(ipc.docMarkupRects.mock.calls.map((c) => [c[1], c[2], c[3]])).toEqual([
    [0, "highlight", [[0, 200, 10, 12]]],
    [1, "highlight", [[0, 201, 10, 12]]],
  ]);
});

test("REQ-ANN-20 underline and strikeout selections send their own markup kind", async () => {
  ipc.docTextSpan.mockResolvedValue({ text: "x", rects: [[0, 0, 5, 5]], count: 1 });
  ipc.docMarkupRects.mockClear();
  for (const kind of ["underline", "strikeout"] as const) {
    useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 0 } }, style: { rgb: null, width: 2, opacity: 1 } });
    await markSelection(kind);
  }
  expect(ipc.docMarkupRects.mock.calls.map((c) => c[2])).toEqual(["underline", "strikeout"]);
});


const mark = { page: 0, index: 2, kind: "Highlight", contents: "", author: "", editable: true, rect: [10, 20, 30, 10], color: null, covered: "" };

test("REQ-ANN-11 marking text opens the comment field when the setting is on", async () => {
  ipc.docTextSpan.mockResolvedValue({ text: "x", rects: [[10, 20, 30, 10]], count: 1 });
  ipc.docAnnotations.mockResolvedValue([mark]);
  useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 0 } } });
  await markSelection("highlight");
  expect(useStore.getState().markComment).toMatchObject({ doc: 1, page: 0, index: 2 });
});

test("REQ-ANN-11 marking text opens no comment field when the setting is off", async () => {
  ipc.docTextSpan.mockResolvedValue({ text: "x", rects: [[10, 20, 30, 10]], count: 1 });
  ipc.docAnnotations.mockResolvedValue([mark]);
  useStore.setState({ settings: { ...useStore.getState().settings, commentOnMark: false }, textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 0 } } });
  await markSelection("highlight");
  expect(useStore.getState().markComment).toBeNull();
});

test("REQ-ANN-11 a click on marked text opens its comment and saving writes the contents", async () => {
  ipc.docAnnotations.mockResolvedValue([mark]);
  await commentMarkAt(1, 0, 15, 25);
  expect(useStore.getState().markComment).toMatchObject({ index: 2 });
  saveMarkComment("why?");
  expect(ipc.docAnnotationContents).toHaveBeenCalledWith(1, 0, 2, "why?");
  expect(useStore.getState().markComment).toBeNull();
  await commentMarkAt(1, 0, 90, 90);
  expect(useStore.getState().markComment).toBeNull();
});
