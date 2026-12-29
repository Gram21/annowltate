import type { AnnotationItem, Link } from "../model/doc";
import {
  appPrint,
  authorGet,
  docAnnotations,
  docFormFields,
  docLinks,
  docOutline,
  docTextWords,
  groupSavedDelete,
  groupSavedList,
  languageGet,
  recentList,
  recentOpen,
  sessionStartGet,
  settleGet,
  synctexEditorGet,
  type FormField,
} from "../platform/ipc";
import { inRect, registerDocCloseHook, withoutKey } from "./helpers";
import { useStore } from "./state";

export type { FormField, SavedGroup, SessionStart } from "../platform/ipc";

export const loadTextWords = docTextWords;
export const loadOutline = docOutline;
export const loadAnnotations = docAnnotations;
export const loadLanguage = () => languageGet();
export const loadAuthor = () => authorGet();
export const loadEditorCommand = () => synctexEditorGet();
export const loadSessionStart = () => sessionStartGet();
export const loadSettle = () => settleGet();
export const keepEdits = (doc: number) => useStore.setState((st) => ({ conflict: withoutKey(st.conflict, doc) }));
export const printNow = appPrint;
export const loadRecent = recentList;
export const openRecent = recentOpen;
export const listSavedGroups = groupSavedList;
export const deleteSavedGroup = groupSavedDelete;

let formFieldsCache: { doc: number; rev: number; pages: Promise<FormField[][]> } | null = null;
let docAnnotsCache: { doc: number; rev: number; items: Promise<AnnotationItem[]> } | null = null;
const linksCache = new Map<string, { doc: number; links: Promise<Link[]> }>();

registerDocCloseHook((id) => {
  if (formFieldsCache?.doc === id) formFieldsCache = null;
  if (docAnnotsCache?.doc === id) docAnnotsCache = null;
  for (const [k, v] of linksCache) if (v.doc === id) linksCache.delete(k);
});

export function loadLinks(doc: number, page: number, rev?: number): Promise<Link[]> {
  const r = rev ?? useStore.getState().docs[doc]?.rev;
  if (r === undefined) return docLinks(doc, page);
  const key = `${doc}:${r}:${page}`;
  const hit = linksCache.get(key);
  if (hit) return hit.links;
  const links = docLinks(doc, page);
  linksCache.set(key, { doc, links });
  links.catch(() => {
    if (linksCache.get(key)?.links === links) linksCache.delete(key);
  });
  return links;
}

export function loadFields(doc: number, rev: number, page: number): Promise<FormField[]> {
  if (formFieldsCache?.doc !== doc || formFieldsCache.rev !== rev) {
    const pages = docFormFields(doc);
    formFieldsCache = { doc, rev, pages };
    pages.catch(() => {
      if (formFieldsCache?.pages === pages) formFieldsCache = null;
    });
  }
  return formFieldsCache.pages.then((p) => p[page] ?? []);
}

function cachedAnnotations(doc: number, rev?: number): Promise<AnnotationItem[]> {
  const r = rev ?? useStore.getState().docs[doc]?.rev;
  if (r === undefined) return docAnnotations(doc);
  if (docAnnotsCache?.doc !== doc || docAnnotsCache.rev !== r) {
    const items = docAnnotations(doc);
    docAnnotsCache = { doc, rev: r, items };
    items.catch(() => {
      if (docAnnotsCache?.items === items) docAnnotsCache = null;
    });
  }
  return docAnnotsCache.items;
}

export const loadNotes = (doc: number, page: number, rev?: number) =>
  cachedAnnotations(doc, rev).then((all) => {
    const here = all.filter((a) => a.page === page && !["Link", "Widget", "Popup"].includes(a.kind));
    return here
      .filter((n) => n.editable && n.kind === "Text")
      .map((n) => {
        const over = here.filter((o) => o.index > n.index);
        const [x, y, w, h] = n.rect;
        const spots = [[0.5, 0.5], [0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]].map(([u, v]) => [x + w * u!, y + h * v!]);
        return { ...n, at: spots.find((p) => !over.some((o) => inRect(o.rect, p))) ?? spots[0]! };
      });
  });
