import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docAnnotations: vi.fn(),
  markdownExport: vi.fn(async () => true),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { run, useStore } from "./store";

beforeEach(() => {
  ipc.docAnnotations.mockReset();
  ipc.markdownExport.mockClear();
});

test("REQ-ANN-140 annot.exportMarkdown saves the Markdown of the active document", async () => {
  useStore.setState({ active: 7, locale: "en" });
  ipc.docAnnotations.mockResolvedValue([{ page: 0, index: 0, kind: "Highlight", contents: "why?", author: "", editable: false, rect: [0, 0, 1, 1], color: null, covered: "quoted" }]);
  run("annot.exportMarkdown");
  await vi.waitFor(() => expect(ipc.markdownExport).toHaveBeenCalled());
  expect(ipc.docAnnotations).toHaveBeenCalledWith(7);
  expect(ipc.markdownExport).toHaveBeenCalledWith("annotations.md", "## Page 1: Highlight\n\n> quoted\n\nwhy?\n");
});
