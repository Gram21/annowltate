const SOFT = 40;

/** REQ-SIG-30 */
export function removeBackground(rgba: Uint8ClampedArray, threshold: number): void {
  for (let i = 0; i < rgba.length; i += 4) {
    const lum = 0.299 * rgba[i]! + 0.587 * rgba[i + 1]! + 0.114 * rgba[i + 2]!;
    const keep = Math.min(1, Math.max(0, (threshold - lum) / SOFT));
    rgba[i + 3] = Math.round(rgba[i + 3]! * keep);
  }
}

export function recolor(rgba: Uint8ClampedArray, [r, g, b]: [number, number, number]): void {
  for (let i = 0; i < rgba.length; i += 4) {
    rgba[i] = r;
    rgba[i + 1] = g;
    rgba[i + 2] = b;
  }
}

export function opaqueBounds(rgba: Uint8ClampedArray, width: number, height: number): [number, number, number, number] | null {
  let x0 = width, y0 = height, x1 = -1, y1 = -1;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++)
      if (rgba[(y * width + x) * 4 + 3]! > 8) {
        x0 = Math.min(x0, x);
        y0 = Math.min(y0, y);
        x1 = Math.max(x1, x);
        y1 = Math.max(y1, y);
      }
  return x1 < 0 ? null : [x0, y0, x1 - x0 + 1, y1 - y0 + 1];
}

// REQ-SIG-40
export function cropBounds(rgba: Uint8ClampedArray, width: number, height: number): [number, number, number, number] | null {
  const b = opaqueBounds(rgba, width, height);
  if (!b) return null;
  const m = Math.round(width * 0.02);
  const x0 = Math.max(0, b[0] - m), y0 = Math.max(0, b[1] - m);
  const x1 = Math.min(width, b[0] + b[2] + m), y1 = Math.min(height, b[1] + b[3] + m);
  return [x0, y0, x1 - x0, y1 - y0];
}

export function hexRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

// REQ-SIG-100
export function resizeKeepingAspect(width: number, dx: number, min = 30): number {
  return Math.max(min, width + dx);
}

// REQ-SIG-90
export function signatureRect(cx: number, cy: number, width: number, aspect: number): [number, number, number, number] {
  const h = width / aspect;
  return [Math.max(0, cx - width / 2), Math.max(0, cy - h / 2), width, h];
}
