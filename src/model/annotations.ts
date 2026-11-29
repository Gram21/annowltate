import type { AnnotationItem } from "./doc";
import type { Key } from "./i18n";

const TYPE_KEYS: Record<string, Key> = {
  Text: "annotations.type.Text",
  FreeText: "annotations.type.FreeText",
  Highlight: "annotations.type.Highlight",
  Underline: "annotations.type.Underline",
  StrikeOut: "annotations.type.StrikeOut",
  Squiggly: "annotations.type.Squiggly",
  Square: "annotations.type.Square",
  Circle: "annotations.type.Circle",
  Ink: "annotations.type.Ink",
  Line: "annotations.type.Line",
  Polygon: "annotations.type.Polygon",
  PolyLine: "annotations.type.PolyLine",
  Stamp: "annotations.type.Stamp",
};

export type AnnotationEntry = { label: string; swatch: string | null; covered: string | null };

export function annotationsMarkdown(items: AnnotationItem[], t: (k: Key) => string): string {
  const quote = (s: string) => s.split(/\r?\n/).map((l) => `> ${l}`).join("\n");
  const blocks = items.map((a) => {
    const { label, covered } = annotationEntry(a, t);
    return [`## ${t("annotations.page")} ${a.page + 1}: ${label}`, covered && quote(covered), a.contents].filter(Boolean).join("\n\n");
  });
  return `${blocks.join("\n\n")}\n`;
}

export function annotationEntry(a: AnnotationItem, t: (k: Key) => string): AnnotationEntry {
  const key = TYPE_KEYS[a.kind];
  return {
    label: key ? t(key) : a.kind,
    swatch: a.color ? `rgb(${a.color.join(" ")})` : null,
    covered: a.covered || null,
  };
}
