import { beforeEach, expect, test, vi } from "vitest";

const docAnnotationStyle = vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  return vi.fn(async () => undefined);
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), docAnnotationStyle }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { defaultStyle } from "../model/markup";
import { restyleAnnotation, useStore } from "./store";

beforeEach(() => {
  docAnnotationStyle.mockClear();
});

test("REQ-FRM-140 restyle sends the panel fill color with the stroke style", () => {
  useStore.setState({ style: { ...defaultStyle, rgb: [30, 120, 255], fill: [255, 190, 0], width: 4, opacity: 0.5 } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], [30, 120, 255], [255, 190, 0], 4, 0.5);
});

test("REQ-FRM-140 restyle with the default panel keeps the existing fill", () => {
  useStore.setState({ style: defaultStyle });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], null, undefined, 2, 1);
});

test("REQ-FRM-140 restyle with the no fill button sends a null fill to clear", () => {
  useStore.setState({ style: { ...defaultStyle, fill: null } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], null, null, 2, 1);
});
