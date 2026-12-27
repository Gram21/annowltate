export type Rgb = [number, number, number];

export const HEX_COLOR_RE = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i;

export function hexToRgb(hex: string): Rgb | null {
  const m = HEX_COLOR_RE.exec(hex);
  return m ? [parseInt(m[1]!, 16), parseInt(m[2]!, 16), parseInt(m[3]!, 16)] : null;
}

export function hexToRgbOr(hex: string, fallback: Rgb): Rgb {
  return hexToRgb(hex) ?? fallback;
}
