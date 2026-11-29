export type MarkupKind = "highlight" | "underline" | "strikeout";
export type Tool = MarkupKind | "select";
export type Pt = { x: number; y: number };

export const markupColor: Record<MarkupKind, [number, number, number]> = {
  highlight: [255, 235, 0],
  underline: [30, 120, 255],
  strikeout: [230, 40, 40],
};

export function regionOf(a: Pt, b: Pt, zoom: number): [number, number, number, number] {
  return [Math.min(a.x, b.x) / zoom, Math.min(a.y, b.y) / zoom, Math.abs(a.x - b.x) / zoom, Math.abs(a.y - b.y) / zoom];
}

export const toggleTool = (current: Tool | null, next: Tool): Tool | null => (current === next ? null : next);
