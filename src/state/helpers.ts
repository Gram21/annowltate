import type { AnnotationItem } from "../model/doc";
import type { Key } from "../model/i18n";
import { scrollToDestination } from "../model/linkPreview";
import { docSetView } from "../platform/ipc";
import type { DocView, RedactMark, Store } from "./types";

export const RESTORE_VIEW_DELAY_MS = 150;
export const SESSION_SAVE_DEBOUNCE_MS = 500;
export const SYNCTEX_HIGHLIGHT_MS = 2000;

export function withoutKey<T>(m: Record<number, T>, id: number): Record<number, T> {
  const { [id]: _gone, ...rest } = m;
  return rest;
}

export function toAppError(e: unknown): { code: string; detail: string } {
  if (typeof e === "object" && e !== null) {
    const obj = e as Record<string, unknown>;
    const code = "code" in obj && obj.code !== undefined ? String(obj.code) : e instanceof Error ? e.message : String(e);
    const detail = "detail" in obj && obj.detail !== undefined ? String(obj.detail) : e instanceof Error ? e.message : "";
    return { code, detail };
  }
  return { code: String(e), detail: "" };
}

export const errorCode = (e: unknown): string => toAppError(e).code;

export const docFailed = (key: Key, setState: (p: { docError: { key: Key; detail: string } }) => void) => (e: unknown) =>
  setState({ docError: { key, detail: toAppError(e).detail } });

export function viewOf(s: Pick<Store, "active" | "current" | "zoom" | "views">, id: number): DocView | undefined {
  return id === s.active ? { page: s.current, zoom: s.zoom } : s.views[id];
}

export async function saveDocView(s: Pick<Store, "active" | "current" | "zoom" | "views">, id: number): Promise<void> {
  const view = viewOf(s, id);
  if (view) await docSetView(id, view.page, view.zoom).catch(() => undefined);
}

export function dropDocState(s: Store, id: number): Partial<Store> {
  return {
    docs: withoutKey(s.docs, id),
    placeholders: withoutKey(s.placeholders, id),
    redactMarks: withoutKey(s.redactMarks, id),
    scroll: withoutKey(s.scroll, id),
    stale: withoutKey(s.stale, id),
    dirty: withoutKey(s.dirty, id),
    conflict: withoutKey(s.conflict, id),
    liveOff: withoutKey(s.liveOff, id),
    views: withoutKey(s.views, id),
    reloaded: withoutKey(s.reloaded, id),
    signed: withoutKey(s.signed, id),
  };
}

export const allPages = (count: number): number[] => Array.from({ length: count }, (_, i) => i);

export const inRect = (r: AnnotationItem["rect"], [x = 0, y = 0]: readonly number[]): boolean =>
  x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];

export function remapMarksIn(
  redactMarks: Record<number, RedactMark[]>,
  doc: number,
  pageOf: (page: number) => number | null,
): Record<number, RedactMark[]> {
  const next = (redactMarks[doc] ?? []).flatMap((m) => {
    const page = pageOf(m.page);
    return page === null ? [] : [{ page, rect: m.rect }];
  });
  return next.length ? { ...redactMarks, [doc]: next } : withoutKey(redactMarks, doc);
}

export function switchTo(s: Store, active: number | null): Partial<Store> {
  if (active === s.active) return {};
  const views = s.active === null ? s.views : { ...s.views, [s.active]: { page: s.current, zoom: s.zoom } };
  const view = active === null ? undefined : views[active];
  const reloaded = active === null ? s.reloaded : withoutKey(s.reloaded, active);
  return { active, views, current: view?.page ?? 0, zoom: view?.zoom ?? s.zoom, annotSel: null, reloaded };
}

/** REQ-VIW-250: scrolls the view so that `top` points of `page` sit at its top edge, once the page is laid out. */
export function showDestination(page: number, top: number, zoom: number): void {
  const el = document.getElementById(`page-${page}`);
  const view = el?.closest<HTMLElement>(".view");
  if (!el || !view) return;
  view.scrollTop = scrollToDestination(view.scrollTop, el.getBoundingClientRect().top - view.getBoundingClientRect().top, top, zoom);
}

const docCloseHooks = new Set<(id: number) => void>();

export function registerDocCloseHook(cb: (id: number) => void): () => void {
  docCloseHooks.add(cb);
  return () => {
    docCloseHooks.delete(cb);
  };
}

export function notifyDocClosed(id: number): void {
  for (const cb of docCloseHooks) cb(id);
}
