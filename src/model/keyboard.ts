import type { Pt } from "./markup";

export const KEY_STEP = 2;
export const KEY_STEP_LARGE = 20;

const DIRECTIONS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

export function arrowDelta(key: string, shift: boolean): Pt | null {
  const d = DIRECTIONS[key];
  if (!d) return null;
  const step = shift ? KEY_STEP_LARGE : KEY_STEP;
  return { x: d[0] * step, y: d[1] * step };
}

export function addPt(a: Pt, b: Pt): Pt {
  return { x: a.x + b.x, y: a.y + b.y };
}

export function clampPt(p: Pt, size: { width: number; height: number }): Pt {
  return { x: Math.min(Math.max(p.x, 0), size.width), y: Math.min(Math.max(p.y, 0), size.height) };
}

export function boundsOf(pts: Pt[]): [number, number, number, number] {
  const xs = pts.map((p) => p.x);
  const ys = pts.map((p) => p.y);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return [x, y, Math.max(...xs) - x, Math.max(...ys) - y];
}

export const shapeFromPoints = (a: Pt, b: Pt): [number, number, number, number] => boundsOf([a, b]);

export function resizedRect(rect: [number, number, number, number], delta: Pt): [number, number, number, number] {
  return [rect[0], rect[1], Math.max(1, rect[2] + delta.x), Math.max(1, rect[3] + delta.y)];
}

export const movedRect = (rect: [number, number, number, number], delta: Pt): [number, number, number, number] => [rect[0] + delta.x, rect[1] + delta.y, rect[2], rect[3]];

export function pngAspect(base64: string): number {
  const bytes = atob(base64.slice(0, 32));
  const u32 = (o: number) => ((bytes.charCodeAt(o) << 24) | (bytes.charCodeAt(o + 1) << 16) | (bytes.charCodeAt(o + 2) << 8) | bytes.charCodeAt(o + 3)) >>> 0;
  return u32(16) / u32(20);
}
