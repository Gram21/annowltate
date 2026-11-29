export type MarkupKind = "highlight" | "underline" | "strikeout";
export type ShapeKind = "rect" | "ellipse" | "line" | "arrow" | "ink" | "note" | "freetext";
export type Tool = MarkupKind | ShapeKind | "select" | "move" | "resize" | "eraser" | "style" | "sign" | "redact" | "redact.markText";

export const shapeKinds: ShapeKind[] = ["rect", "ellipse", "line", "arrow", "ink", "note", "freetext"];
export const isShape = (t: Tool | null): t is ShapeKind => t !== null && (shapeKinds as string[]).includes(t);
export const shapeColor: Record<ShapeKind, [number, number, number]> = {
  rect: [220, 40, 40],
  ellipse: [220, 40, 40],
  line: [220, 40, 40],
  arrow: [220, 40, 40],
  ink: [30, 120, 255],
  note: [255, 190, 0],
  freetext: [20, 20, 20],
};
export const NOTE_SIZE = 24;
export const wantsText = (t: ShapeKind) => t === "note" || t === "freetext";
export type Pt = { x: number; y: number };

export type AnnotationStyle = { rgb: [number, number, number] | null; fill?: [number, number, number] | null; width: number; opacity: number; fontSize?: number; border?: [number, number, number] | null };
export const defaultStyle: AnnotationStyle = { rgb: null, width: 2, opacity: 1 };
export const styleColors: [number, number, number][] = [
  [255, 235, 0],
  [220, 40, 40],
  [255, 190, 0],
  [30, 120, 255],
  [40, 160, 60],
  [20, 20, 20],
  [150, 60, 200],
  [0, 174, 239],
  [236, 0, 140],
  [128, 128, 128],
  [255, 255, 255],
];

export const markupColor: Record<MarkupKind, [number, number, number]> = {
  highlight: [255, 235, 0],
  underline: [30, 120, 255],
  strikeout: [230, 40, 40],
};

export const hexToRgb = (hex: string): [number, number, number] | null => {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  return m ? [parseInt(m[1]!, 16), parseInt(m[2]!, 16), parseInt(m[3]!, 16)] : null;
};
export const withColor = (palette: [number, number, number][], c: [number, number, number]) => (palette.some((p) => p.join() === c.join()) ? palette : [...palette, c]);

export function regionOf(a: Pt, b: Pt, zoom: number): [number, number, number, number] {
  return [Math.min(a.x, b.x) / zoom, Math.min(a.y, b.y) / zoom, Math.abs(a.x - b.x) / zoom, Math.abs(a.y - b.y) / zoom];
}

export const toPoints = (pts: Pt[], zoom: number): [number, number][] => pts.map((p) => [p.x / zoom, p.y / zoom]);

export type PageSpan = { page: number; region: [number, number, number, number] };

export function spanRegions(first: number, a: Pt, last: number, b: Pt, sizes: { width: number; height: number }[], zoom: number): PageSpan[] {
  if (first === last) return [{ page: first, region: regionOf(a, b, zoom) }];
  const [from, to, start, end] = first < last ? [first, last, a, b] : [last, first, b, a];
  return Array.from({ length: to - from + 1 }, (_, i) => {
    const page = from + i;
    const { width, height } = sizes[page] ?? { width: 0, height: 0 };
    const top = page === from ? start.y / zoom : 0;
    const bottom = page === to ? end.y / zoom : height;
    return { page, region: [0, top, width, Math.max(bottom - top, 0)] as [number, number, number, number] };
  });
}

export const toggleTool =(current: Tool | null, next: Tool): Tool | null => (current === next ? null : next);
