import { beforeEach, expect, test, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  docPlaceSignature: vi.fn(() => Promise.resolve()),
  sigAdd: vi.fn((png: string) => Promise.resolve(["old", png])),
  sigRemove: vi.fn(() => Promise.resolve(["old"])),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

import { translate } from "../model/i18n";
import { addSignature, pickSignature, placeSignature, removeSignature, useStore } from "./store";

beforeEach(() => {
  useStore.setState({ signNotice: false, tool: null, signature: null, signatures: ["old", "new"] });
});

test("REQ-SIG-120 the not-a-digital-signature notice shows on the first placement only", () => {
  placeSignature(1, 0, [0, 0, 10, 10], 0);
  expect(useStore.getState().signNotice).toBe(true);
  expect(translate("en", "sign.notice")).toContain("not a digital signature");
  useStore.setState({ signNotice: false });
  placeSignature(1, 0, [0, 0, 10, 10], 0);
  expect(useStore.getState().signNotice).toBe(false);
});

test("REQ-SIG-90 placing a picked signature sends page, rect and index and ends the tool", () => {
  pickSignature(1);
  expect(useStore.getState()).toMatchObject({ tool: "sign", signature: 1 });
  placeSignature(3, 2, [10, 20, 100, 50], 1);
  expect(ipc.docPlaceSignature).toHaveBeenCalledWith(3, 2, [10, 20, 100, 50], 1);
  expect(useStore.getState().tool).toBeNull();
});

test("REQ-SIG-60 saving a signature adds it to the library", async () => {
  addSignature("abc");
  await vi.waitFor(() => expect(useStore.getState().signatures).toEqual(["old", "abc"]));
  expect(ipc.sigAdd).toHaveBeenCalledWith("abc");
});

test("REQ-SIG-70 deleting a signature removes it from the library", async () => {
  removeSignature(1);
  await vi.waitFor(() => expect(useStore.getState().signatures).toEqual(["old"]));
  expect(ipc.sigRemove).toHaveBeenCalledWith(1);
});
