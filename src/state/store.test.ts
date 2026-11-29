import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({ docFormReset: vi.fn(() => Promise.resolve()), docFormFlatten: vi.fn(() => Promise.resolve()) }));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { flattenForm, resetForm, run, useStore } from "./store";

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
