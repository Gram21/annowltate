import { expect, test, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(async () => undefined));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { docAnnotationStyle } from "./ipc";

test("REQ-FRM-140 the style call sends stroke color, fill color, width and opacity", async () => {
  await docAnnotationStyle(3, 1, [10, 20], [220, 40, 40], [255, 255, 0], 2, 0.5);
  expect(invoke).toHaveBeenCalledWith("doc_annotation_style", {
    doc: 3,
    page: 1,
    at: [10, 20],
    rgb: [220, 40, 40],
    fill: [255, 255, 0],
    keepFill: false,
    width: 2,
    opacity: 0.5,
    fontSize: null,
    border: null,
    keepBorder: true,
  });
});

test("REQ-FRM-140 a null fill is sent so the backend removes the fill", async () => {
  await docAnnotationStyle(3, 1, [10, 20], null, null, 2, 1);
  expect(invoke).toHaveBeenLastCalledWith("doc_annotation_style", expect.objectContaining({ rgb: null, fill: null, keepFill: false }));
});

test("REQ-FRM-140 an undefined fill is sent as keep so the backend leaves the fill alone", async () => {
  await docAnnotationStyle(3, 1, [10, 20], null, undefined, 2, 1);
  expect(invoke).toHaveBeenLastCalledWith("doc_annotation_style", expect.objectContaining({ fill: null, keepFill: true }));
});

test("REQ-FRM-100 the style call sends the free text font size", async () => {
  await docAnnotationStyle(3, 1, [10, 20], null, undefined, 2, 1, 18);
  expect(invoke).toHaveBeenLastCalledWith("doc_annotation_style", expect.objectContaining({ fontSize: 18 }));
});

test("REQ-FRM-100 the style call sends a border color, and null clears it", async () => {
  await docAnnotationStyle(3, 1, [10, 20], null, undefined, 2, 1, undefined, [0, 0, 255]);
  expect(invoke).toHaveBeenLastCalledWith("doc_annotation_style", expect.objectContaining({ border: [0, 0, 255], keepBorder: false }));
  await docAnnotationStyle(3, 1, [10, 20], null, undefined, 2, 1, undefined, null);
  expect(invoke).toHaveBeenLastCalledWith("doc_annotation_style", expect.objectContaining({ border: null, keepBorder: false }));
});
