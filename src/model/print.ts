export type PageSource = "all" | "current" | "selected" | "range";
export type Parity = "all" | "odd" | "even";
export type Orientation = "auto" | "portrait" | "landscape";
export type Scale = "fit" | "actual" | number;
export type Margins = "none" | "narrow" | "default" | "wide";
export type Duplex = "off" | "long" | "short";
export type PerSheet = 1 | 2 | 4 | 6 | 9;

export type PrintOptions = {
  source: PageSource;
  range: string;
  parity: Parity;
  reverse: boolean;
  copies: number;
  collate: boolean;
  perSheet: PerSheet;
  orientation: Orientation;
  scale: Scale;
  margins: Margins;
  annotations: boolean;
  grayscale: boolean;
  duplex: Duplex;
};

export const defaultPrintOptions: PrintOptions = {
  source: "all",
  range: "",
  parity: "all",
  reverse: false,
  copies: 1,
  collate: true,
  perSheet: 1,
  orientation: "auto",
  scale: "fit",
  margins: "default",
  annotations: true,
  grayscale: false,
  duplex: "off",
};

export const perSheetChoices: PerSheet[] = [1, 2, 4, 6, 9];

const RANGE_PART = /^(\d*)-(\d*)$|^(\d+)$/;

/** REQ-VIW-382 */
export function parseRanges(text: string, count: number): number[] | null {
  const pages = new Set<number>();
  for (const raw of text.split(",")) {
    const part = raw.trim();
    if (part === "") continue;
    const m = RANGE_PART.exec(part);
    if (!m) return null;
    const single = m[3];
    const from = single !== undefined ? Number(single) : m[1] === "" ? 1 : Number(m[1]);
    const to = single !== undefined ? from : m[2] === "" ? count : Number(m[2]);
    if (from < 1 || to > count || from > to) return null;
    for (let p = from; p <= to; p++) pages.add(p - 1);
  }
  return pages.size === 0 ? null : [...pages].sort((a, b) => a - b);
}

// REQ-VIW-380
/** REQ-VIW-383 */
export function printPages(opts: PrintOptions, count: number, selected: number[], current: number): number[] {
  const clamp = (p: number) => Math.max(0, Math.min(count - 1, p));
  const base =
    opts.source === "all"
      ? Array.from({ length: count }, (_, i) => i)
      : opts.source === "current"
        ? [clamp(current)]
        : opts.source === "selected"
          ? selected.length ? [...selected].sort((a, b) => a - b) : [clamp(current)]
          : parseRanges(opts.range, count) ?? [];
  const kept = base.filter((p) => opts.parity === "all" || (opts.parity === "odd") === (p % 2 === 0));
  return opts.reverse ? kept.reverse() : kept;
}

export const clampCopies = (n: number): number => Math.max(1, Math.min(999, Math.floor(n) || 1));
export const clampScale = (n: number): number => Math.max(10, Math.min(400, Math.round(n) || 100));

/** REQ-VIW-384 */
export function printSequence(pages: number[], copies: number, collate: boolean): number[] {
  const n = clampCopies(copies);
  if (collate) return Array.from({ length: n }, () => pages).flat();
  return pages.flatMap((p) => Array.from({ length: n }, () => p));
}

const grids: Record<PerSheet, { portrait: [number, number]; landscape: [number, number] }> = {
  1: { portrait: [1, 1], landscape: [1, 1] },
  2: { portrait: [1, 2], landscape: [2, 1] },
  4: { portrait: [2, 2], landscape: [2, 2] },
  6: { portrait: [2, 3], landscape: [3, 2] },
  9: { portrait: [3, 3], landscape: [3, 3] },
};

/** REQ-VIW-385 */
export function sheetGrid(perSheet: PerSheet, landscape: boolean): { cols: number; rows: number } {
  const [cols, rows] = grids[perSheet][landscape ? "landscape" : "portrait"];
  return { cols, rows };
}

export function sheets(sequence: number[], perSheet: PerSheet): (number | null)[][] {
  const out: (number | null)[][] = [];
  for (let i = 0; i < sequence.length; i += perSheet) {
    out.push(Array.from({ length: perSheet }, (_, k) => sequence[i + k] ?? null));
  }
  return out;
}

const margins: Record<Margins, string> = { none: "0", narrow: "5mm", default: "10mm", wide: "20mm" };

/** REQ-VIW-386 */
export function pageRule(orientation: Orientation, margin: Margins): string {
  return `@page { size: ${orientation}; margin: ${margins[margin]}; }`;
}

export function cssPx(points: number, percent: number): number {
  return (points * 96 * percent) / (72 * 100);
}
