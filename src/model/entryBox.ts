/**
 * REQ-VIW-285: fits the link preview to the destination's own entry (bibliography item, glossary entry, ...). Port of
 * SaiLoR's `src/model/refPreview.ts` (GPL-3.0-only), itself a compact port of the essential steps of SumatraPDF's
 * DetectEntryBox: anchor on the text line nearest the destination, expand it into a gap-bounded run (gutters between
 * columns are wider than the spacing within a line, so the run never leaves its column), then walk the following lines
 * until the next entry starts (a line back at the entry's left margin) or a paragraph gap.
 *
 * Works on page words in points from the top-left of the shown page (y grows downward), so it is pure.
 * Not ported from SumatraPDF, as in SaiLoR: equation boxes and entries that continue in the next column.
 */

/** A piece of page text: `x`/`y` is its top-left corner, `w`/`h` its extent, in points. */
export type PreviewTextItem = { str: string; x: number; y: number; w: number; h: number };

export type EntryBox = { x: number; y: number; w: number; h: number };

/** Items within this vertical distance belong to the same text line. */
const LINE_BAND = 3;
/** A horizontal gap wider than this is a column gutter, not word spacing. */
const COLUMN_GAP = 20;
/** How close to the entry's left edge counts as back at the margin. */
const MARGIN_TOL = 3;
/** A continuation line at least this far right of the margin marks a hanging indent; any later line back at the margin then ends the entry. */
const HANG_INDENT_MIN = 5;
/** A vertical gap beyond this many line heights is a paragraph break. */
const GAP_FACTOR = 1.8;
/** Never fit a box taller than this part of the page. */
const MAX_HEIGHT_FRAC = 0.25;
/** Padding around the fitted bounding box. */
const PAD = 4;
/** Minimum non-whitespace glyph items on a page before entry detection runs. */
const MIN_GLYPHS = 8;
/** Left tolerance (points) when matching an imprecise destination x to its column. */
const ANCHOR_COL_LEFT_TOL = 15;
/** Vertical search window around destY (points above and below) for the anchor line. */
const ANCHOR_ABOVE = 5;
const ANCHOR_BELOW = 30;
/** Minimum fallback line height in points. */
const MIN_LINE_HEIGHT = 8;

type Line = { y: number; items: PreviewTextItem[] };
type Run = { left: number; right: number; items: PreviewTextItem[] };

/** The longest run of the line's items around the one nearest `seedX` that never crosses a gap wider than `COLUMN_GAP`. */
function runExtent(line: Line, seedX: number): Run {
  const its = [...line.items].sort((a, b) => a.x - b.x);
  let seed = 0;
  let best = Infinity;
  its.forEach((it, i) => {
    const d = seedX < it.x ? it.x - seedX : seedX > it.x + it.w ? seedX - (it.x + it.w) : 0;
    if (d < best) {
      best = d;
      seed = i;
    }
  });
  let lo = seed;
  let hi = seed;
  while (lo > 0 && its[lo]!.x - (its[lo - 1]!.x + its[lo - 1]!.w) <= COLUMN_GAP) lo--;
  while (hi < its.length - 1 && its[hi + 1]!.x - (its[hi]!.x + its[hi]!.w) <= COLUMN_GAP) hi++;
  const items = its.slice(lo, hi + 1);
  const last = items[items.length - 1]!;
  return { left: items[0]!.x, right: last.x + last.w, items };
}

const runText = (run: Run) =>
  run.items
    .map((it) => it.str)
    .join("")
    .trimStart();

/**
 * The bounding box of the single entry the destination `destX`/`destY` points at, or `null` where the page's text
 * yields none (a sparse or image-only page, a destination in empty space). Callers then show a plain window of the page.
 */
export function detectEntryBox(items: PreviewTextItem[], destX: number | null, destY: number, pageHeight: number): EntryBox | null {
  const glyphs = items.filter((it) => it.str.trim() !== "");
  if (glyphs.length < MIN_GLYPHS) return null;

  // 1. Cluster items into lines by y.
  const sorted = [...glyphs].sort((a, b) => a.y - b.y || a.x - b.x);
  const lines: Line[] = [];
  for (const it of sorted) {
    const line = lines[lines.length - 1];
    if (line && Math.abs(it.y - line.y) <= LINE_BAND) line.items.push(it);
    else lines.push({ y: it.y, items: [it] });
  }

  // 2. Anchor line: nearest to destY within [-ANCHOR_ABOVE, +ANCHOR_BELOW], with text at or right of the destination's column. The small
  // left tolerance lets a "[1]" that starts a little left of an imprecise destX match.
  const colLeft = destX !== null ? destX - ANCHOR_COL_LEFT_TOL : -Infinity;
  let anchor: Line | null = null;
  let bestDist = Infinity;
  for (const line of lines) {
    if (line.y < destY - ANCHOR_ABOVE || line.y > destY + ANCHOR_BELOW) continue;
    if (!line.items.some((it) => it.x + it.w > colLeft)) continue;
    const d = Math.abs(line.y - destY);
    if (d < bestDist) {
      bestDist = d;
      anchor = line;
    }
  }
  if (!anchor) return null;

  // 3. The entry's first line: the gap-bounded run around the destination. Expanding left also finds the entry's real
  // start when a link's destX lands mid-line.
  const first = runExtent(anchor, destX ?? anchor.items[0]!.x);
  const entryLeft = first.left;
  const lineH = Math.max(MIN_LINE_HEIGHT, first.items.reduce((m, it) => Math.max(m, it.h), 0));

  // 4. Walk the following lines and collect the entry's continuation lines.
  const included = [first];
  let lastY = anchor.y;
  let colRight = first.right;
  let sawIndent = false;
  for (const line of lines) {
    if (line.y <= anchor.y + LINE_BAND) continue;
    const run = runExtent(line, entryLeft);
    // A line with text only in the neighbouring column neither belongs to the entry nor ends it.
    if (run.right < entryLeft - COLUMN_GAP || run.left > colRight + 2 * COLUMN_GAP) continue;
    if (line.y - lastY > GAP_FACTOR * lineH) break;
    const atMargin = run.left <= entryLeft + MARGIN_TOL;
    if (atMargin && (sawIndent || /^[[\d]/.test(runText(run)))) break;
    if (line.y + lineH - anchor.y > MAX_HEIGHT_FRAC * pageHeight) break;
    if (!atMargin && run.left >= entryLeft + HANG_INDENT_MIN) sawIndent = true;
    included.push(run);
    lastY = line.y;
    colRight = Math.max(colRight, run.right);
  }

  // 5. Padded bounding box of everything included.
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const run of included) {
    for (const it of run.items) {
      minX = Math.min(minX, it.x);
      minY = Math.min(minY, it.y);
      maxX = Math.max(maxX, it.x + it.w);
      maxY = Math.max(maxY, it.y + it.h);
    }
  }
  return { x: minX - PAD, y: minY - PAD, w: maxX - minX + 2 * PAD, h: maxY - minY + 2 * PAD };
}
