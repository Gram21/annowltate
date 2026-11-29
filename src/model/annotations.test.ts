import { expect, test } from "vitest";
import type { AnnotationItem } from "./doc";
import { annotationEntry } from "./annotations";
import { translate } from "./i18n";

const item = (over: Partial<AnnotationItem>): AnnotationItem => ({
  page: 0,
  index: 0,
  kind: "Highlight",
  contents: "",
  author: "",
  editable: false,
  rect: [0, 0, 10, 10],
  color: null,
  covered: "",
  ...over,
});

test("REQ-ANN-120 list entries show localized type, color swatch and covered text", () => {
  const t = (k: Parameters<typeof translate>[1]) => translate("de", k);
  const e = annotationEntry(item({ color: [255, 200, 0], covered: "Body text" }), t);
  expect(e).toEqual({ label: "Hervorhebung", swatch: "rgb(255 200 0)", covered: "Body text" });
});

test("REQ-ANN-120 unknown types keep their PDF name and empty covered text is omitted", () => {
  const t = (k: Parameters<typeof translate>[1]) => translate("en", k);
  const e = annotationEntry(item({ kind: "Caret" }), t);
  expect(e).toEqual({ label: "Caret", swatch: null, covered: null });
  expect(annotationEntry(item({ kind: "Squiggly" }), t).label).toBe("Squiggly underline");
});
