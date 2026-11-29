import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ docAnnotationDelete: vi.fn(async () => undefined), docAnnotationContents: vi.fn(async () => undefined), docAnnotationRemove: vi.fn(async () => undefined), docAnnotationReply: vi.fn(async () => undefined) }));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  vi.stubGlobal("document", { getElementById: () => null, querySelector: () => null });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { deleteAnnotation, eraseAt, replyAnnotation, setAnnotationContents, useStore } from "./store";

const sel = { doc: 1, page: 2, index: 0, rect: [10, 10, 20, 20] as [number, number, number, number] };

const open = (id: number) =>
  useStore.getState().upsert({ id, rev: 0, title: `d${id}`, pages: Array.from({ length: 5 }, () => ({ width: 600, height: 800 })) }, true);

beforeEach(() => {
  useStore.setState({ tabs: [], groups: [], active: null, closed: [], docs: {}, views: {}, current: 0, zoom: 1, find: null, history: { back: [], forward: [] }, mode: "continuous", returnMode: "continuous", annotSel: null });
  ipc.docAnnotationDelete.mockClear();
  ipc.docAnnotationContents.mockClear();
  ipc.docAnnotationRemove.mockClear();
  ipc.docAnnotationReply.mockClear();
});

test("REQ-ANN-130 jumping to an annotation and selecting it keeps the selection", () => {
  open(1);
  useStore.getState().jumpTo(sel.page);
  useStore.getState().selectAnnot(sel);
  expect(useStore.getState().current).toBe(sel.page);
  expect(useStore.getState().annotSel).toEqual(sel);
});

test("deleting an annotation clears the selection", () => {
  useStore.setState({ annotSel: sel });
  deleteAnnotation(1, 2, 0);
  expect(useStore.getState().annotSel).toBeNull();
  expect(ipc.docAnnotationDelete).toHaveBeenCalledWith(1, 2, 0);
});

test("erasing an annotation clears the selection", () => {
  useStore.setState({ annotSel: sel });
  eraseAt(1, 2, 5, 5);
  expect(useStore.getState().annotSel).toBeNull();
});

test("editing the contents of an annotation clears the selection", () => {
  useStore.setState({ annotSel: sel });
  setAnnotationContents(1, 2, 0, "text");
  expect(useStore.getState().annotSel).toBeNull();
});

test("REQ-ANN-240 replying sends the text for the parent annotation and keeps the selection", () => {
  useStore.setState({ annotSel: sel });
  replyAnnotation(1, 2, 0, "agreed");
  expect(ipc.docAnnotationReply).toHaveBeenCalledWith(1, 2, 0, "agreed");
  expect(useStore.getState().annotSel).toEqual(sel);
});

test("changing the page clears the selection, but a repeat of the same page keeps it", () => {
  open(1);
  useStore.setState({ annotSel: sel, current: sel.page });
  useStore.getState().setCurrent(sel.page);
  expect(useStore.getState().annotSel).toEqual(sel);
  useStore.getState().goPage(sel.page);
  expect(useStore.getState().annotSel).toEqual(sel);
  useStore.getState().goPage(0);
  expect(useStore.getState().annotSel).toBeNull();
  useStore.setState({ annotSel: sel, current: sel.page });
  useStore.getState().setCurrent(0);
  expect(useStore.getState().annotSel).toBeNull();
});

test("switching tabs clears the selection", () => {
  open(1);
  open(2);
  useStore.setState({ annotSel: sel });
  useStore.getState().activate(1);
  expect(useStore.getState().annotSel).toBeNull();
});
