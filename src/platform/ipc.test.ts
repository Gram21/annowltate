import { beforeEach, expect, test, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { docFormFlatten, docFormReset } from "./ipc";

beforeEach(() => invoke.mockClear());

test("REQ-FRM-70 reset sends doc_form_reset with the document id", async () => {
  await docFormReset(3);
  expect(invoke).toHaveBeenCalledWith("doc_form_reset", { doc: 3 });
});

test("REQ-FRM-80 flatten sends doc_form_flatten with the document id", async () => {
  await docFormFlatten(3);
  expect(invoke).toHaveBeenCalledWith("doc_form_flatten", { doc: 3 });
});
