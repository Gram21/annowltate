import { annotationsMarkdown } from "../model/annotations";
import type { AnnotationItem } from "../model/doc";
import { format, translate, type Key } from "../model/i18n";
import { markupColor, shapeColor, type MarkupKind } from "../model/markup";
import { dropSlot, emptyPick, moveSlot, splitEvery, target } from "../model/pages";
import { hexToRgb } from "../model/profiles";
import { joinText, pageRanges, selectAll, stepFocus, TEXT_END, type CharPos, type TextSel } from "../model/textsel";
import {
  docAnnotate,
  docAnnotationContents,
  docAnnotationDelete,
  docAnnotationMove,
  docAnnotationRemove,
  docAnnotationReply,
  docAnnotationResize,
  docAnnotations,
  docAnnotationStyle,
  docCharAt,
  docFormFlatten,
  docFormReset,
  docFormSet,
  docMarkup,
  docMarkupRects,
  docPageEdit,
  docPagesDelete,
  docPagesInsertBlank,
  docPagesMove,
  docPagesSplit,
  docPlaceSignature,
  docRedact,
  docSaveAs,
  docTextRects,
  docTextSpan,
  docUnitBounds,
  markdownExport,
  sigAdd,
  sigRemove,
  type AnnotationSpec,
  type TextSpan,
} from "../platform/ipc";
import { allPages, inRect, remapMarksIn, toAppError, withoutKey } from "./helpers";
import { commitSettings } from "./settings";
import { useStore } from "./state";
import { closeDoc } from "./tabs";
import type { RedactMark } from "./types";

export function applyMarkup(doc: number, page: number, region: [number, number, number, number]) {
  const kind = useStore.getState().tool;
  if (kind === "highlight" || kind === "underline" || kind === "strikeout")
    return docMarkup(doc, page, kind, region, useStore.getState().style.rgb ?? markupColor[kind]).catch(() => undefined);
}

const textSpans = (sel: TextSel) => Promise.all(pageRanges(sel).map(({ page, start, end }) => docTextSpan(sel.doc, page, start, end).then((span) => ({ page, ...span }))));
const announceText = (key: Key, vars: Record<string, number>) => {
  const { locale } = useStore.getState();
  useStore.setState({ announce: format(locale, key, vars) });
};

export const hitText = (doc: number, page: number, x: number, y: number): Promise<CharPos | null> =>
  docCharAt(doc, page, [x, y]).then((index) => (index === null ? null : { page, index }), () => null);

export const loadTextRects = (doc: number, page: number, start: number, end: number): Promise<TextSpan["rects"]> =>
  docTextSpan(doc, page, start, end).then((span) => span.rects, () => []);

let pageTextQueue: Promise<unknown> = Promise.resolve();
export const loadPageText = (doc: number, page: number, live: () => boolean = () => true): Promise<string> => {
  const run = pageTextQueue.then(() => (live() ? docTextSpan(doc, page, 0, TEXT_END).then((span) => span.text, () => "") : ""));
  pageTextQueue = run;
  return run;
};

export function selectUnit(doc: number, at: CharPos, unit: "word" | "line"): Promise<TextSel | null> {
  return docUnitBounds(doc, at.page, at.index, unit).then((b) => (b ? { doc, anchor: { page: at.page, index: b[0] }, focus: { page: at.page, index: b[1] } } : null), () => null);
}

export function announceSelection(sel: TextSel) {
  void textSpans(sel).then((spans) => announceText("text.selected", { n: joinText(spans.map((s) => s.text)).length }), () => undefined);
}

export function selectPage(doc: number, page: number) {
  const sel = selectAll(doc, page);
  useStore.setState({ textSel: sel });
  announceSelection(sel);
}

export async function copySelection() {
  const sel = useStore.getState().textSel;
  if (!sel) return;
  const text = joinText((await textSpans(sel).catch(() => [])).map((s) => s.text));
  if (!text) return;
  await navigator.clipboard.writeText(text).catch(() => undefined);
  announceText("text.copied", { n: text.length });
}

const markupTypes = ["Highlight", "Underline", "StrikeOut", "Squiggly"];
const markupType: Record<MarkupKind, string> = { highlight: "Highlight", underline: "Underline", strikeout: "StrikeOut" };
const toComment = (doc: number, a: AnnotationItem) => ({ doc, page: a.page, index: a.index, kind: a.kind, rect: a.rect, contents: a.contents });

// REQ-ANN-11
export async function commentMarkAt(doc: number, page: number, x: number, y: number) {
  const hit = (await docAnnotations(doc).catch(() => []))
    .filter((a) => a.page === page && a.editable && markupTypes.includes(a.kind) && inRect(a.rect, [x, y]))
    .pop();
  if (hit) useStore.setState({ markComment: toComment(doc, hit) });
}

export const editNote = (doc: number, a: AnnotationItem) => useStore.setState({ markComment: toComment(doc, a) });

export function saveMarkComment(text: string) {
  const c = useStore.getState().markComment;
  useStore.setState({ markComment: null });
  if (c && text !== c.contents) void docAnnotationContents(c.doc, c.page, c.index, text).catch(() => undefined);
}

// REQ-ANN-10
export async function markSelection(kind: MarkupKind) {
  const sel = useStore.getState().textSel;
  if (!sel) return;
  const rgb = useStore.getState().settings.markColors?.[kind] ?? markupColor[kind];
  useStore.setState({ textSel: null });
  let first = -1;
  for (const { page, rects } of await textSpans(sel).catch(() => [])) {
    if (!rects.length) continue;
    if ((await docMarkupRects(sel.doc, page, kind, rects, rgb).then(() => true, () => false)) && first < 0) first = page;
  }
  if (first < 0 || useStore.getState().settings.commentOnMark === false) return;
  const made = (await docAnnotations(sel.doc).catch(() => [])).filter((a) => a.page === first && a.editable && a.kind === markupType[kind]).pop();
  if (made) useStore.setState({ markComment: toComment(sel.doc, made) });
}

// REQ-VIW-391
export async function selectionWords(): Promise<number> {
  const sel = useStore.getState().textSel;
  if (!sel) return 0;
  const text = joinText((await textSpans(sel).catch(() => [])).map((x) => x.text));
  return text.split(/\s+/).filter(Boolean).length;
}

export async function moveSelection(doc: number, page: number, dir: 1 | -1, word: boolean) {
  const cur = useStore.getState().textSel;
  if (!cur || cur.doc !== doc) return useStore.setState({ textSel: { doc, anchor: { page, index: 0 }, focus: { page, index: 0 } } });
  const pages = useStore.getState().docs[doc]?.pages.length ?? 0;
  const near = [cur.focus.page - 1, cur.focus.page, cur.focus.page + 1].filter((p) => p >= 0 && p < pages);
  const counts = new Map(await Promise.all(near.map((p) => docTextSpan(doc, p, 0, 0).then((s) => [p, s.count] as const, () => [p, 0] as const))));
  let focus = stepFocus(cur, dir, (p) => counts.get(p) ?? 0, pages);
  if (word) {
    const b = await docUnitBounds(doc, focus.page, focus.index, "word").catch(() => null);
    if (b) focus = { page: focus.page, index: dir > 0 ? b[1] : b[0] };
  }
  const next = { ...cur, focus };
  useStore.setState({ textSel: next });
  announceSelection(next);
}

export const setField = (doc: number, id: number, value: string) => void docFormSet(doc, id, value).catch(() => undefined);
export const resetForm = (doc: number) => void docFormReset(doc).catch(() => undefined);
export function flattenForm(doc: number) {
  useStore.setState({ flattenAsk: null });
  void docFormFlatten(doc).catch(() => undefined);
}

const sameMark = (a: RedactMark, b: RedactMark) => a.page === b.page && a.rect.every((v, i) => v === b.rect[i]);

function addMarks(doc: number, marks: RedactMark[]) {
  useStore.setState((s) => {
    const next = [...(s.redactMarks[doc] ?? [])];
    for (const m of marks) if (!next.some((n) => sameMark(n, m))) next.push(m);
    return next.length ? { redactMarks: { ...s.redactMarks, [doc]: next } } : {};
  });
}

function remapMarks(doc: number, pageOf: (page: number) => number | null) {
  useStore.setState((s) => ({ redactMarks: remapMarksIn(s.redactMarks, doc, pageOf) }));
}

export function movePages(doc: number, moving: number[], to: number) {
  const count = useStore.getState().docs[doc]?.pages.length ?? 0;
  const rest = allPages(count).filter((p) => !moving.includes(p));
  const order = [...rest.slice(0, to), ...allPages(count).filter((p) => moving.includes(p)), ...rest.slice(to)];
  return docPagesMove(doc, moving, to).then(() => remapMarks(doc, (p) => order.indexOf(p))).catch(() => undefined);
}

export function deletePages(doc: number, pages: number[]) {
  return docPagesDelete(doc, pages).then(() => {
    remapMarks(doc, (p) => (pages.includes(p) ? null : p - pages.filter((q) => q < p).length));
    useStore.setState({ picked: emptyPick });
  }).catch(() => undefined);
}

export function rotatePages(doc: number, pages: number[], edit: "rotateCw" | "rotateCcw") {
  return docPageEdit(doc, pages, edit).then(() => remapMarks(doc, (p) => (pages.includes(p) ? null : p))).catch(() => undefined);
}

export function insertBlankPage(doc: number, at: number) {
  return docPagesInsertBlank(doc, at).then(() => remapMarks(doc, (p) => (p >= at ? p + 1 : p))).catch(() => undefined);
}

export function movePicked(delta: number) {
  const s = useStore.getState();
  const count = s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0);
  const moving = target(s.picked.pages, s.current);
  const first = moving[0]!;
  const last = moving[moving.length - 1]!;
  if ((delta < 0 && first === 0) || (delta > 0 && last === count - 1)) return;
  const before = delta < 0 ? first - 1 : last + 2;
  useStore.setState({ picked: { pages: moving.map((p) => p + delta), anchor: first + delta }, current: s.current + delta });
  return movePages(s.active!, moving, dropSlot(moving, before));
}

export function applyPageAsk(value: number) {
  const s = useStore.getState();
  useStore.setState({ pageAsk: null });
  if (s.active === null || !Number.isInteger(value) || value < 1) return;
  const count = s.docs[s.active]?.pages.length ?? 0;
  if (s.pageAsk === "splitEvery") return void docPagesSplit(s.active, splitEvery(count, value)).catch(() => undefined);
  const moving = target(s.picked.pages, s.current);
  const first = moveSlot(count, moving.length, value);
  useStore.setState({ picked: { pages: moving.map((_, i) => first + i), anchor: first }, current: first });
  return void movePages(s.active, moving, first);
}

// REQ-PGE-200
export const markArea = (doc: number, page: number, rect: RedactMark["rect"]) => addMarks(doc, [{ page, rect }]);

// REQ-PGE-210
export const markText = (doc: number, page: number, region: number[]) =>
  docTextRects(doc, page, region).then((rects) => addMarks(doc, rects.map((rect) => ({ page, rect }))), () => undefined);

export function markMatches() {
  const { active, find } = useStore.getState();
  if (active === null) return;
  if (!find || find.doc !== active || !find.hits.length) return useStore.setState({ findOpen: true });
  addMarks(active, find.hits.flatMap((h) => h.rects.map((rect) => ({ page: h.page, rect }))));
}

// REQ-PGE-230
export const removeMark = (doc: number, index: number) =>
  useStore.setState((s) => ({ redactMarks: { ...s.redactMarks, [doc]: (s.redactMarks[doc] ?? []).filter((_, i) => i !== index) } }));

// REQ-PGE-230
export const clearMarks = (doc: number) => useStore.setState((s) => ({ redactMarks: withoutKey(s.redactMarks, doc) }));

// REQ-PGE-240
export function askRedact() {
  const { active, redactMarks } = useStore.getState();
  if (active !== null && redactMarks[active]?.length) useStore.setState({ redactAsk: { doc: active, sanitize: true }, redactNotice: null, redactError: null });
}

export const setMarkColor = (kind: MarkupKind, rgb: [number, number, number] | null) =>
  commitSettings((s) => {
    const { [kind]: _old, ...rest } = s.markColors ?? {};
    return { ...s, markColors: rgb ? { ...rest, [kind]: rgb } : rest };
  });

export const setRedactFill = (redactFill: string) => commitSettings((s) => ({ ...s, redactFill }));
export const setRedactSanitize = (sanitize: boolean) => useStore.setState((st) => ({ redactAsk: st.redactAsk && { ...st.redactAsk, sanitize } }));
export function cancelRedact() {
  useStore.setState({ redactAsk: null });
}

// REQ-PGE-240
export async function confirmRedact() {
  const ask = useStore.getState().redactAsk;
  if (!ask) return;
  const marks = useStore.getState().redactMarks[ask.doc] ?? [];
  const pages = [...new Set(marks.map((m) => m.page))].sort((a, b) => a - b).map((page) => ({ page, rects: marks.filter((m) => m.page === page).map((m) => m.rect) }));
  useStore.setState({ redactAsk: null, redactError: null });
  let raster: number[];
  try {
    ({ raster_pages: raster } = await docRedact(ask.doc, pages, ask.sanitize, !!useStore.getState().signed[ask.doc], hexToRgb(useStore.getState().settings.redactFill)));
  } catch (e) {
    useStore.setState({ redactError: { key: "redact.failed", detail: toAppError(e).detail } });
    return;
  }
  useStore.setState((s) => ({ redactMarks: withoutKey(s.redactMarks, ask.doc), redactNotice: raster.length ? raster : null }));
  try {
    if (await docSaveAs(ask.doc, "-redacted")) await closeDoc(ask.doc);
  } catch (e) {
    useStore.setState({ redactError: { key: "redact.saveFailed", detail: toAppError(e).detail } });
  }
}

export const exportAnnotationsMarkdown = async (doc: number) =>
  markdownExport("annotations.md", annotationsMarkdown(await docAnnotations(doc), (k) => translate(useStore.getState().locale, k)));

export const deleteAnnotation = (doc: number, page: number, index: number) => {
  useStore.setState({ annotSel: null });
  void docAnnotationDelete(doc, page, index).catch(() => undefined);
};

export const setAnnotationContents = (doc: number, page: number, index: number, contents: string) => {
  useStore.setState({ annotSel: null });
  void docAnnotationContents(doc, page, index, contents).catch(() => undefined);
};

export const replyAnnotation = (doc: number, page: number, index: number, contents: string) => {
  void docAnnotationReply(doc, page, index, contents).catch(() => undefined);
};

export const eraseAt = (doc: number, page: number, x: number, y: number) => {
  useStore.setState({ annotSel: null });
  void docAnnotationRemove(doc, page, x, y).catch(() => undefined);
};

export const moveAnnotation = (doc: number, page: number, at: number[], by: number[]) => void docAnnotationMove(doc, page, at, by).catch(() => undefined);
export const resizeAnnotation = (doc: number, page: number, at: number[], by: number[]) => void docAnnotationResize(doc, page, at, by).catch(() => undefined);

let signNoticed = false;
export const placeSignature = (doc: number, page: number, rect: number[], index: number) => {
  useStore.setState((st) => ({ tool: null, signNotice: st.signNotice || !signNoticed }));
  signNoticed = true;
  void docPlaceSignature(doc, page, rect, index).catch(() => undefined);
};

export const addSignature = (png: string) => void sigAdd(png).then((signatures) => useStore.setState({ signatures, signAdd: false })).catch(() => undefined);

export const removeSignature = (index: number) =>
  void sigRemove(index)
    .then((signatures) =>
      useStore.setState((s) => ({
        signatures,
        signature: s.signature === index ? null : s.signature !== null && s.signature > index ? s.signature - 1 : s.signature,
        tool: s.signature === index && s.tool === "sign" ? null : s.tool,
      })),
    )
    .catch(() => undefined);

export const pickSignature = (index: number) => useStore.setState((s) => (s.tool === "sign" && s.signature === index ? { tool: null } : { tool: "sign", signature: index }));

export function annotate(doc: number, page: number, spec: Omit<AnnotationSpec, "rgb" | "width" | "opacity">) {
  const kind = spec.kind as keyof typeof shapeColor;
  const { style } = useStore.getState();
  void docAnnotate(doc, page, { ...spec, rgb: style.rgb ?? shapeColor[kind], width: style.width, opacity: style.opacity }).catch(() => undefined);
}

export function restyleAnnotation(doc: number, page: number, at: number[]) {
  const { style } = useStore.getState();
  void docAnnotationStyle(doc, page, at, style.rgb, style.fill, style.width, style.opacity, style.fontSize, style.border).catch(() => undefined);
}
