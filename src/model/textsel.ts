export type CharPos = { page: number; index: number };
export type TextSel = { doc: number; anchor: CharPos; focus: CharPos };
export type PageRange = { page: number; start: number; end: number };

export const TEXT_END = 0x7fffffff;

const atOrBefore = (a: CharPos, b: CharPos) => a.page < b.page || (a.page === b.page && a.index <= b.index);

export function ordered(sel: Pick<TextSel, "anchor" | "focus">): [CharPos, CharPos] {
  return atOrBefore(sel.anchor, sel.focus) ? [sel.anchor, sel.focus] : [sel.focus, sel.anchor];
}

export const isCollapsed = (sel: Pick<TextSel, "anchor" | "focus">) => sel.anchor.page === sel.focus.page && sel.anchor.index === sel.focus.index;

export function pageRanges(sel: Pick<TextSel, "anchor" | "focus">): PageRange[] {
  const [a, b] = ordered(sel);
  return Array.from({ length: b.page - a.page + 1 }, (_, i) => {
    const page = a.page + i;
    return { page, start: page === a.page ? a.index : 0, end: page === b.page ? b.index : TEXT_END };
  });
}

export const selectAll = (doc: number, page: number): TextSel => ({ doc, anchor: { page, index: 0 }, focus: { page, index: TEXT_END } });

export function stepFocus(sel: Pick<TextSel, "focus">, dir: 1 | -1, count: (page: number) => number, pages: number): CharPos {
  const { page, index } = sel.focus;
  const next = index + dir;
  if (next >= 0 && next < count(page)) return { page, index: next };
  const other = page + dir;
  if (other < 0 || other >= pages) return sel.focus;
  return { page: other, index: dir > 0 ? 0 : Math.max(count(other) - 1, 0) };
}

// REQ-VIW-310
export const joinText = (parts: string[]) => parts.filter((p) => p.length > 0).join("\n");
