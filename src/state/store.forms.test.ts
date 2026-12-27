import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ docFormFields: vi.fn((_doc: number) => Promise.resolve([[{ id: 1 }], [], [{ id: 2 }]])), docFormReset: vi.fn(() => Promise.resolve()), docFormFlatten: vi.fn(() => Promise.resolve()), docAnnotations: vi.fn((_doc: number) => Promise.resolve([])) }));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { flattenForm, loadFields, loadNotes, resetForm, run, useStore } from "./store";

beforeEach(() => {
  ipc.docFormReset.mockClear();
  ipc.docFormFlatten.mockClear();
  useStore.setState({ active: 4, flattenAsk: null });
});

test("REQ-FRM-70 reset runs on the active document without a confirmation", () => {
  run("form.reset");
  expect(ipc.docFormReset).toHaveBeenCalledWith(4);
});

test("REQ-FRM-80 flatten asks for confirmation before changing the document", () => {
  run("form.flatten");
  expect(useStore.getState().flattenAsk).toBe(4);
  expect(ipc.docFormFlatten).not.toHaveBeenCalled();
});

test("REQ-FRM-80 confirmed flatten clears the prompt and runs once", () => {
  run("form.flatten");
  flattenForm(4);
  expect(useStore.getState().flattenAsk).toBeNull();
  expect(ipc.docFormFlatten).toHaveBeenCalledTimes(1);
  expect(ipc.docFormFlatten).toHaveBeenCalledWith(4);
});

test("REQ-FRM-70 REQ-FRM-80 form commands do nothing without an active document", () => {
  useStore.setState({ active: null });
  run("form.reset");
  run("form.flatten");
  expect(ipc.docFormReset).not.toHaveBeenCalled();
  expect(useStore.getState().flattenAsk).toBeNull();
});

test("REQ-FRM-70 resetForm forwards the document id", () => {
  resetForm(9);
  expect(ipc.docFormReset).toHaveBeenCalledWith(9);
});

test("REQ-FRM-10 all pages share one field request per document revision", async () => {
  ipc.docFormFields.mockClear();
  const pages = await Promise.all([0, 1, 2].map((p) => loadFields(9, 0, p)));
  expect(pages.map((f) => f.map((x) => x.id))).toEqual([[1], [], [2]]);
  expect(ipc.docFormFields).toHaveBeenCalledTimes(1);
  await loadFields(9, 1, 0);
  expect(ipc.docFormFields).toHaveBeenCalledTimes(2);
});

test("REQ-FRM-10 a failed field request is retried", async () => {
  ipc.docFormFields.mockClear();
  ipc.docFormFields.mockReturnValueOnce(Promise.reject(new Error("x")));
  await expect(loadFields(10, 0, 0)).rejects.toThrow();
  expect((await loadFields(10, 0, 0)).map((x) => x.id)).toEqual([1]);
  expect(ipc.docFormFields).toHaveBeenCalledTimes(2);
});

test("loadNotes shares one docAnnotations fetch per document revision", async () => {
  ipc.docAnnotations.mockClear();
  useStore.setState({ docs: { 11: { id: 11, rev: 0, title: "a", pages: [{ width: 100, height: 100 }] } } });
  await Promise.all([loadNotes(11, 0), loadNotes(11, 1)]);
  expect(ipc.docAnnotations).toHaveBeenCalledTimes(1);
  useStore.setState({ docs: { 11: { id: 11, rev: 1, title: "a", pages: [{ width: 100, height: 100 }] } } });
  await loadNotes(11, 0);
  expect(ipc.docAnnotations).toHaveBeenCalledTimes(2);
});
