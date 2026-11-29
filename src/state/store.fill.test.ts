import { beforeEach, expect, test, vi } from "vitest";

const docAnnotationStyle = vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined, removeItem: () => undefined });
  return vi.fn(async () => undefined);
});
const docMarkup = vi.hoisted(() => vi.fn(async () => undefined));
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), docAnnotationStyle, docMarkup }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => undefined) }));

import { defaultStyle } from "../model/markup";
import { applyMarkup, restyleAnnotation, useStore } from "./store";

beforeEach(() => {
  docAnnotationStyle.mockClear();
});

test("REQ-FRM-140 restyle sends the panel fill color with the stroke style", () => {
  useStore.setState({ style: { ...defaultStyle, rgb: [30, 120, 255], fill: [255, 190, 0], width: 4, opacity: 0.5 } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], [30, 120, 255], [255, 190, 0], 4, 0.5, undefined, undefined);
});

test("REQ-FRM-140 restyle with the default panel keeps the existing fill", () => {
  useStore.setState({ style: defaultStyle });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], null, undefined, 2, 1, undefined, undefined);
});

test("REQ-FRM-140 restyle with the no fill button sends a null fill to clear", () => {
  useStore.setState({ style: { ...defaultStyle, fill: null } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], null, null, 2, 1, undefined, undefined);
});

test("REQ-FRM-100 restyle sends the panel font size", () => {
  useStore.setState({ style: { ...defaultStyle, fontSize: 18 } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenCalledWith(7, 2, [5, 6], null, undefined, 2, 1, 18, undefined);
});

test("REQ-ANN-40 a new highlight is yellow by default and uses the panel color when set", () => {
  useStore.setState({ tool: "highlight", style: defaultStyle });
  applyMarkup(7, 2, [1, 2, 3, 4]);
  expect(docMarkup).toHaveBeenLastCalledWith(7, 2, "highlight", [1, 2, 3, 4], [255, 235, 0]);
  useStore.setState({ style: { ...defaultStyle, rgb: [1, 2, 3] } });
  applyMarkup(7, 2, [1, 2, 3, 4]);
  expect(docMarkup).toHaveBeenLastCalledWith(7, 2, "highlight", [1, 2, 3, 4], [1, 2, 3]);
});

test("REQ-FRM-100 restyle sends the panel border color and null to clear", () => {
  useStore.setState({ style: { ...defaultStyle, border: [0, 0, 255] } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenLastCalledWith(7, 2, [5, 6], null, undefined, 2, 1, undefined, [0, 0, 255]);
  useStore.setState({ style: { ...defaultStyle, border: null } });
  restyleAnnotation(7, 2, [5, 6]);
  expect(docAnnotationStyle).toHaveBeenLastCalledWith(7, 2, [5, 6], null, undefined, 2, 1, undefined, null);
});
