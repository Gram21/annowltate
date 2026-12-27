import type { KeyboardEvent } from "react";
import { format, translate, type Key } from "../../model/i18n";
import { addPt, arrowDelta, boundsOf, clampPt, movedRect, resizedRect, shapeFromPoints } from "../../model/keyboard";
import { isShape, NOTE_SIZE, toPoints, type Pt, type ShapeKind, type Tool } from "../../model/markup";
import { pngAspect, signatureRect } from "../../model/signature";
import {
  annotate,
  applyMarkup,
  copySelection,
  deleteAnnotation,
  eraseAt,
  markArea,
  moveAnnotation,
  moveSelection,
  placeSignature,
  resizeAnnotation,
  restyleAnnotation,
  selectPage,
  useStore,
} from "../../state/store";

export function say(key: Key, vars: Record<string, number | string> = {}) {
  const locale = useStore.getState().locale;
  const text = Object.keys(vars).length ? format(locale, key, vars) : translate(locale, key);
  useStore.setState({ announce: text });
}

export function commitShape(doc: number, page: number, kind: ShapeKind, [a, b, ...rest]: Pt[]) {
  if (kind === "ink") {
    if (!b) return false;
    annotate(doc, page, { kind, rect: boundsOf([a!, b, ...rest]), points: toPoints([a!, b, ...rest], 1), text: "" });
    return true;
  }
  const r = shapeFromPoints(a!, b!);
  if (kind === "line" || kind === "arrow") {
    if (r[2] <= 2 && r[3] <= 2) return false;
    annotate(doc, page, { kind, rect: r, points: toPoints([a!, b!], 1), text: "" });
    return true;
  }
  if (r[2] <= 2 || r[3] <= 2) return false;
  annotate(doc, page, { kind, rect: r, points: [], text: "" });
  return true;
}

const isRegion = (t: Tool | null): t is "highlight" | "underline" | "strikeout" | "redact" =>
  t === "highlight" || t === "underline" || t === "strikeout" || t === "redact";

export function commitRegion(doc: number, page: number, kind: "highlight" | "underline" | "strikeout" | "redact", r: [number, number, number, number]) {
  if (kind === "redact") {
    if (r[2] <= 2 || r[3] <= 2) return false;
    markArea(doc, page, r);
    return true;
  }
  if (r[2] <= 0 && r[3] <= 0) return false;
  applyMarkup(doc, page, r);
  return true;
}

export function textKeys(e: KeyboardEvent<HTMLDivElement>, doc: number, page: number): boolean {
  const s = useStore.getState();
  const mod = e.ctrlKey || e.metaKey;
  const key = e.key.toLowerCase();
  const mine = s.textSel?.doc === doc;
  const dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
  if (mod && !e.altKey && !e.shiftKey && key === "a") return (e.preventDefault(), selectPage(doc, page), true);
  if (mod && !e.altKey && !e.shiftKey && key === "c" && mine) return (e.preventDefault(), void copySelection(), true);
  if (e.key === "Escape" && mine) return (e.preventDefault(), useStore.setState({ textSel: null }), true);
  if (dir && e.shiftKey && !e.altKey && (mine || s.tool === "select")) return (e.preventDefault(), void moveSelection(doc, page, dir, mod), true);
  return false;
}

export function keyboardPlacement(e: KeyboardEvent<HTMLDivElement>, doc: number, page: number, size: { width: number; height: number }) {
  if (e.target !== e.currentTarget) return;
  if (textKeys(e, doc, page)) return;
  const s = useStore.getState();
  const sel = s.annotSel?.doc === doc && s.annotSel.page === page ? s.annotSel : null;
  const at = s.keys?.doc === doc && s.keys.page === page ? s.keys : null;
  const tool = s.tool;
  const delta = arrowDelta(e.key, e.shiftKey);
  const handle = () => e.preventDefault();

  if (e.key === "Escape") {
    if (at?.draft) {
      useStore.setState({ keys: { ...at, draft: null } });
      say("kb.cancelled");
    } else if (sel) {
      useStore.setState({ annotSel: null });
      say("kb.deselected");
    } else if (at) {
      useStore.setState({ keys: null });
      say("kb.cancelled");
    } else return;
    return handle();
  }
  if (e.key === "Delete" && sel) {
    deleteAnnotation(doc, page, sel.index);
    say("kb.deleted");
    return handle();
  }
  if (delta && sel) {
    const [x, y, w, h] = sel.rect;
    const by = [delta.x, delta.y];
    if (e.altKey) {
      resizeAnnotation(doc, page, [x + w / 2, y + h / 2], by);
      const rect = resizedRect(sel.rect, delta);
      useStore.setState({ annotSel: { ...sel, rect } });
      say("kb.resized", { w: Math.round(rect[2]), h: Math.round(rect[3]) });
    } else {
      moveAnnotation(doc, page, [x + w / 2, y + h / 2], by);
      const rect = movedRect(sel.rect, delta);
      useStore.setState({ annotSel: { ...sel, rect } });
      say("kb.moved", { x: Math.round(rect[0]), y: Math.round(rect[1]) });
    }
    return handle();
  }

  if (!tool || !(isShape(tool) || isRegion(tool) || tool === "eraser" || tool === "sign" || tool === "style")) return;
  const draft = at?.draft?.kind === tool ? at.draft : null;
  const cur = at ?? { x: size.width / 2, y: size.height / 2 };
  if (delta) {
    const next = clampPt(addPt(cur, delta), size);
    const points = draft?.kind === "ink" ? [...draft.points, next] : draft?.points ?? [];
    useStore.setState({ keys: { doc, page, x: next.x, y: next.y, draft: draft && { kind: draft.kind, points } } });
    say("kb.cursor", { x: Math.round(next.x), y: Math.round(next.y) });
    return handle();
  }
  if (e.key !== "Enter" && e.key !== " ") return;
  handle();
  const label = translate(s.locale, `cmd.${tool}` as Key);
  const where = { x: Math.round(cur.x), y: Math.round(cur.y) };
  if (tool === "eraser") {
    eraseAt(doc, page, cur.x, cur.y);
    return say("kb.erased", where);
  }
  if (tool === "sign") {
    const index = s.signature;
    const png = index === null ? undefined : s.signatures[index];
    if (index === null || png === undefined) return;
    placeSignature(doc, page, signatureRect(cur.x, cur.y, s.signWidth, pngAspect(png)), index);
    return say("kb.signed", where);
  }
  if (tool === "style") {
    restyleAnnotation(doc, page, [cur.x, cur.y]);
    return say("kb.styled", where);
  }
  if (tool === "note" || tool === "freetext") {
    const rect: [number, number, number, number] = tool === "note" ? [cur.x, cur.y, NOTE_SIZE, NOTE_SIZE] : [cur.x, cur.y, 120, 24];
    useStore.setState({ keys: { doc, page, x: cur.x, y: cur.y, draft: null }, keyText: { doc, page, kind: tool, rect } });
    return say("kb.noteText");
  }
  if (!isShape(tool) && !isRegion(tool)) return;
  if (!draft) {
    useStore.setState({ keys: { doc, page, x: cur.x, y: cur.y, draft: { kind: tool, points: [cur] } } });
    return say("kb.started", { tool: label, ...where });
  }
  const pts = draft.kind === "ink" ? draft.points : [draft.points[0]!, cur];
  useStore.setState({ keys: { doc, page, x: cur.x, y: cur.y, draft: null } });
  const added = isShape(draft.kind) ? commitShape(doc, page, draft.kind, pts) : isRegion(draft.kind) && commitRegion(doc, page, draft.kind, shapeFromPoints(pts[0]!, cur));
  if (added) say("kb.added", { tool: label });
}
