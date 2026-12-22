import { create } from "zustand";
import { clampZoom, fitPage, fitWidth, zoomIn, zoomOut } from "../model/zoom";
import { nextTheme, parseTheme, type Theme } from "../model/theme";
import { clampPage, nextMode, viewModes, type ViewMode } from "../model/views";
import { emptyHistory, goBack, goForward, jump, type History } from "../model/history";
import { firstFrom, wrapIndex, type Hit } from "../model/search";
import { markupColor, shapeKinds, shapeColor, isShape, toggleTool, defaultStyle, type AnnotationStyle, type MarkupKind, type Pt, type Tool } from "../model/markup";
import { joinText, pageRanges, selectAll, stepFocus, TEXT_END, type CharPos, type TextSel } from "../model/textsel";
import { resolveLocale, translate, type Key } from "../model/i18n";
import { annotationsMarkdown } from "../model/annotations";
import { activeProfile, defaultSettings, exportProfile, hexToRgb, parseSettings, type Profile, type Settings } from "../model/profiles";
import { commands, needsDoc } from "../model/commands";
import { DocInfo, type AnnotationItem } from "../model/doc";
import { scrollToDestination } from "../model/linkPreview";
import { dropSlot, emptyPick, moveSlot, pick, splitEvery, splitGroups, target, type Pick } from "../model/pages";
import { defaultPrintOptions, printPages, printSequence, type PageSource, type PrintOptions } from "../model/print";
import { docLiveSet, docReloadDisk, settleGet, settleSet, appQuit, docRedo, docSave, docSaveAs, onCloseRequested, onConflict, onDirty, appPrint, docAnnotate, docAnnotationRemove, docAnnotationMove, docAnnotationResize, docAnnotationStyle, docSigned, docOcr, ocrLanguages, ocrCancel, onOcrProgress, sigList, sigAdd, sigRemove, docPlaceSignature, setWindowTitle, docMetadata, docProperties, docXmp, type DocProps, docSetMetadata, docRedact, docTextRects, docFormFields, docFormSet, docFormReset, docFormFlatten, type AnnotationSpec, docPageEdit, docPagesDelete, docPagesMove, docPagesInsertBlank, docPagesInsertFiles, docPagesExtract, docPagesSplit, filesMerge, docCharAt, docTextSpan, docTextWords, docUnitBounds, docMarkupRects, type TextSpan, docUndo, docMarkup, tabReopen, recentList, recentOpen, appReady, docSetView, docView, docClose, docLinks, docOutline, docSearch, openUri, docOpen, docUnlock, tabLoad, tabRelocate, fetchTile, onDoc, onReloadFailed, onPasswordRequired, onOpenFailed, onFocusDoc, sessionSave, sessionStartGet, sessionStartSet, sessionRestoreLast, sessionAskPending, groupSave, groupSavedDelete, groupSavedList, type SavedGroup, groupSavedOpen, type SessionStart, type SessionRestored, type SessionSave, tabDetach, tabAdopt, tabMove, onTabIncoming, windowLabel, windowClose, componentsStatus, componentsInstall, componentsRemove, componentsCancel, onComponentProgress, windowNew, windowFocus } from "../platform/ipc";
import type { OcrStatus } from "../model/ocrComponents";
import { docPdfaCheck, docPdfaConvert, type PdfaBlocker, type FormField } from "../platform/ipc";
import { docAnnotations, docAnnotationDelete, docAnnotationContents, docAnnotationReply, authorGet, authorSet, languageGet, languageSet, menuSet, onMenuCommand } from "../platform/ipc";
import { settingsExport, markdownExport, onSynctexTarget, onSynctexError, synctexInverse, synctexEditorGet, synctexEditorSet, type SyncTarget } from "../platform/ipc";
import { adjacentTab, addTab, closeTab, detachedDoc, dropTab, editGroup, emptyTabs, groupTabIds, moveTab, moveToGroup, newGroup, pinTab, placeTabs, renameTab, reopenTab, sortTabs, toggleGroup, updateTab, type SortKey, type TabsState } from "../model/tabs";
import { updateCheck, updateInstall, updateRelaunch } from "../platform/updater";
import { isFullscreen, keepDisplayAwake, setFullscreen } from "../platform/display";

export type UpdateState = { phase: "idle" | "checking" | "available" | "upToDate" | "downloading" | "error"; version: string; notes: string; progress: number | null };

export type Placeholder = { path: string; missing: boolean; loading?: boolean };

type Store = TabsState & {
  docs: Record<number, DocInfo>;
  stale: Record<number, true>;
  dirty: Record<number, true>;
  conflict: Record<number, true>;
  liveOff: Record<number, true>;
  textSel: TextSel | null;
  synctex: SyncTarget | null;
  synctexNotice: { code: string; detail: string } | null;
  openError: { name: string; code: string } | null;
  unlock: { doc: number; name: string; wrong: boolean } | null;
  markStale: (id: number) => void;
  placeholders: Record<number, Placeholder>;
  relocate: (id: number) => void;
  reloaded: Record<number, true>;
  locale: string;
  zoom: number;
  theme: Theme;
  invertPages: boolean;
  settings: Settings;
  settingsOpen: boolean;
  settingsFocus: "synctex" | null;
  mode: ViewMode;
  returnMode: ViewMode;
  current: number;
  ribbon: string;
  picked: Pick;
  pickPage: (page: number, mods: { toggle: boolean; range: boolean }) => void;
  dropPages: (before: number) => void;
  sidebar: boolean;
  presentation: { doc: number; mode: ViewMode; returnMode: ViewMode; zoom: number; current: number; fullscreen: boolean } | null;
  setCurrent: (page: number) => void;
  setMode: (m: ViewMode) => void;
  openFromGrid: (page: number) => void;
  goPage: (page: number) => void;
  panel: "thumbs" | "outline" | "annotations";
  tool: Tool | null;
  printAsk: { doc: number; opts: PrintOptions; picked: number[]; current: number } | null;
  printJob: { doc: number; pages: number[]; opts: PrintOptions } | null;
  meta: string[] | null;
  props: DocProps | null;
  xmp: string | null;
  aboutOpen: boolean;
  update: UpdateState;
  signatures: string[];
  signature: number | null;
  signWidth: number;
  style: AnnotationStyle;
  customColors: [number, number, number][];
  signAdd: boolean;
  signNotice: boolean;
  ocr: { done: number; total: number } | null;
  ocrAsk: OcrAsk | null;
  componentsOpen: boolean;
  components: OcrStatus | null;
  componentsJob: { ids: string[]; id: string; done: number; total: number } | null;
  componentsError: string | null;
  componentsNotice: string | null;
  signed: Record<number, true>;
  pdfa: Pdfa | null;
  flattenAsk: number | null;
  sessionAsk: boolean;
  pageAsk: "movePageTo" | "splitEvery" | null;
  redactMarks: Record<number, RedactMark[]>;
  redactAsk: RedactAsk | null;
  redactNotice: number[] | null;
  redactError: { key: Key; detail: string } | null;
  docError: { key: Key; detail: string } | null;
  find: { doc: number; query: string; hits: Hit[]; index: number } | null;
  findOpen: boolean;
  history: History;
  annotSel: { doc: number; page: number; index: number; rect: AnnotationItem["rect"] } | null;
  markComment: { doc: number; page: number; index: number; kind: string; rect: AnnotationItem["rect"]; contents: string } | null;
  ribbonHidden: boolean;
  selectAnnot: (sel: NonNullable<Store["annotSel"]>) => void;
  keys: { doc: number; page: number; x: number; y: number; draft: { kind: Tool; points: Pt[] } | null } | null;
  keyText: { doc: number; page: number; kind: "note" | "freetext"; rect: [number, number, number, number] } | null;
  announce: string;
  views: Record<number, { page: number; zoom: number }>;
  scroll: Record<number, number>;
  setScroll: (id: number, top: number) => void;
  /** `top` is the destination's top edge in points from the top of the page. */
  jumpTo: (page: number, top?: number | null) => void;
  cycleTheme: () => void;
  setZoom: (z: number) => void;
  upsert: (info: DocInfo, isNew: boolean) => void;
  close: (id: number) => void;
  activate: (id: number) => void;
  reorder: (id: number, to: number) => void;
  sortTabs: (key: SortKey, desc: boolean) => void;
  renameTab: (id: number, name: string) => void;
  setGroup: (id: number, groupId: string | undefined) => void;
  drop: (id: number, target: number, after: boolean, outside: boolean) => void;
  ungroupAll: (groupId: string) => void;
  pin: (id: number, pinned: boolean) => void;
  groupTab: (id: number) => void;
  reopenClosed: () => void;
  ungroupTab: (id: number) => void;
  toggle: (groupId: string) => void;
  rename: (groupId: string, name: string) => void;
  recolor: (groupId: string, color: string) => void;
  groupEdit: { mode: "rename" | "color" | "move" | "saved"; tab: number } | null;
  detachedWindow: boolean;
};

export const COLORS = ["#3d7a9c", "#e8823f", "#6aa84f", "#a64d79", "#c9a227"];

function switchTo(s: Store, active: number | null): Partial<Store> {
  if (active === s.active) return {};
  const views = s.active === null ? s.views : { ...s.views, [s.active]: { page: s.current, zoom: s.zoom } };
  const view = active === null ? undefined : views[active];
  const { [active ?? -1]: _seen, ...reloaded } = s.reloaded;
  return { active, views, current: view?.page ?? 0, zoom: view?.zoom ?? s.zoom, annotSel: null, reloaded };
}

function withoutKey<T>(m: Record<number, T>, id: number): Record<number, T> {
  const { [id]: _gone, ...rest } = m;
  return rest;
}

/** REQ-VIW-250: scrolls the view so that `top` points of `page` sit at its top edge, once the page is laid out. */
function showDestination(page: number, top: number) {
  const el = document.getElementById(`page-${page}`);
  const view = el?.closest<HTMLElement>(".view");
  if (!el || !view) return;
  view.scrollTop = scrollToDestination(view.scrollTop, el.getBoundingClientRect().top - view.getBoundingClientRect().top, top, useStore.getState().zoom);
}

const showCurrentLater = () => setTimeout(() => useStore.getState().goPage(useStore.getState().current), 0);

export const useStore = create<Store>((set, get) => ({
  ...emptyTabs,
  docs: {},
  stale: {},
  dirty: {},
  conflict: {},
  liveOff: {},
  textSel: null,
  synctex: null,
  synctexNotice: null,
  groupEdit: null,
  detachedWindow: false,
  openError: null,
  unlock: null,
  markStale: (id) => set((s) => ({ stale: { ...s.stale, [id]: true } })),
  placeholders: {},
  reloaded: {},
  locale: navigator.language,
  zoom: 1,
  mode: "continuous",
  returnMode: "continuous",
  current: 0,
  ribbon: "annotate",
  picked: emptyPick,
  pickPage: (page, mods) => set((s) => ({ picked: pick(s.picked, page, mods), current: page })),
  dropPages: (before) => {
    const s = get();
    if (s.active === null) return;
    const moving = target(s.picked.pages, s.current);
    set({ picked: emptyPick });
    void movePages(s.active, moving, dropSlot(moving, before));
  },
  sidebar: true,
  presentation: null,
  setCurrent: (current) => set((s) => ({ current, annotSel: current === s.current ? s.annotSel : null })),
  setMode: (mode) => set((s) => ({ mode, returnMode: mode === "grid" ? s.returnMode : mode })),
  openFromGrid: (page) => set((s) => ({ mode: s.returnMode, current: page })),
  panel: "thumbs",
  tool: null,
  printAsk: null,
  printJob: null,
  meta: null,
  props: null,
  xmp: null,
  aboutOpen: false,
  update: { phase: "idle", version: "", notes: "", progress: null },
  signatures: [],
  signature: null,
  signWidth: 150,
  style: defaultStyle,
  customColors: [],
  signAdd: false,
  signNotice: false,
  ocr: null,
  ocrAsk: null,
  componentsOpen: false,
  components: null,
  componentsJob: null,
  componentsError: null,
  componentsNotice: null,
  signed: {},
  pdfa: null,
  flattenAsk: null,
  sessionAsk: false,
  pageAsk: null,
  redactMarks: {},
  redactAsk: null,
  redactNotice: null,
  redactError: null,
  docError: null,
  find: null,
  findOpen: false,
  history: emptyHistory,
  annotSel: null,
  markComment: null,
  ribbonHidden: localStorage.getItem("ribbonHidden") === "1",
  selectAnnot: (annotSel) => set({ annotSel }),
  keys: null,
  keyText: null,
  announce: "",
  views: {},
  scroll: {},
  setScroll: (id, top) => set((s) => ({ scroll: { ...s.scroll, [id]: top } })),
  jumpTo: (page, top) => {
    const from = get().current;
    get().goPage(page);
    set((s) => ({ history: jump(s.history, from, s.current) }));
    if (top) requestAnimationFrame(() => showDestination(get().current, top));
  },
  goPage: (page) => {
    const s = get();
    const count = s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0);
    const current = clampPage(page, count);
    set({ current, annotSel: current === s.current ? s.annotSel : null });
    document.getElementById(`page-${current}`)?.scrollIntoView({ block: "start" });
  },
  // ponytail: localStorage until the config crate stores settings; add a Rust-side settings file then
  theme: parseTheme(localStorage.getItem("theme")),
  invertPages: localStorage.getItem("invertPages") === "1",
  settings: parseSettings(localStorage.getItem("settings")),
  settingsOpen: false,
  settingsFocus: null,
  cycleTheme: () =>
    set((s) => {
      const theme = nextTheme(s.theme);
      localStorage.setItem("theme", theme);
      return { theme };
    }),
  setZoom: (z) => set({ zoom: clampZoom(z) }),
  upsert: (info, isNew) =>
    set((s) => ({
      ...(isNew && !s.tabs.some((t) => t.id === info.id) ? { ...addTab(s, { id: info.id, title: info.title }), ...switchTo(s, info.id) } : updateTab(s, info.id, info.title)),
      ...(!isNew && info.id === s.active ? { current: clampPage(s.current, info.pages.length) } : {}),
      ...(() => {
        const v = s.views[info.id];
        return !isNew && v ? { views: { ...s.views, [info.id]: { ...v, page: clampPage(v.page, info.pages.length) } } } : {};
      })(),
      docs: { ...s.docs, [info.id]: info },
      placeholders: withoutKey(s.placeholders, info.id),
      stale: Object.fromEntries(Object.entries(s.stale).filter(([k]) => Number(k) !== info.id)),
      reloaded: !isNew && info.id !== s.active ? { ...s.reloaded, [info.id]: true as const } : s.reloaded,
    })),
  close: (id) => {
    const before = get().active;
    set((s) => {
      const { [id]: _gone, ...docs } = s.docs;
      const next = closeTab(s, id);
      return { ...next, ...switchTo(s, next.active), docs, placeholders: withoutKey(s.placeholders, id), redactMarks: withoutKey(s.redactMarks, id), scroll: withoutKey(s.scroll, id) };
    });
    if (get().active !== before) showCurrentLater();
  },
  activate: (id) => {
    if (get().active === id || !get().tabs.some((t) => t.id === id)) return;
    set((s) => switchTo(s, id));
    showCurrentLater();
    const ph = get().placeholders[id];
    if (ph && !ph.missing && !ph.loading) {
      const mark = (p: Partial<Placeholder>) => set((s) => (s.placeholders[id] ? { placeholders: { ...s.placeholders, [id]: { ...s.placeholders[id]!, ...p } } } : {}));
      mark({ loading: true });
      tabLoad(id).then(() => set((s) => ({ placeholders: withoutKey(s.placeholders, id) }))).catch(() => mark({ missing: true, loading: false }));
    }
  },
  relocate: (id) => {
    void tabRelocate(id).then((ok) => ok && set((s) => ({ placeholders: withoutKey(s.placeholders, id) }))).catch(() => undefined);
  },
  reorder: (id, to) => set((s) => moveTab(s, id, to)),
  sortTabs: (key, desc) => set((s) => sortTabs(s, key, desc, (id) => s.docs[id]?.pages.length ?? 0)),
  renameTab: (id, name) => set((s) => renameTab(s, id, name)),
  setGroup: (id, groupId) => set((s) => moveToGroup(s, id, groupId)),
  drop: (id, target, after, outside) => set((s) => dropTab(s, id, target, after, outside)),
  ungroupAll: (groupId) => set((s) => groupTabIds(s, groupId).reduce<TabsState>((acc, id) => moveToGroup(acc, id, undefined), s)),
  pin: (id, pinned) => set((s) => pinTab(s, id, pinned)),
  groupTab: (id) =>
    set((s) => {
      const gid = crypto.randomUUID();
      return newGroup(s, [id], { id: gid, name: translate(s.locale, "group.defaultName").replace("{}", String(s.groups.length + 1)), color: COLORS[s.groups.length % COLORS.length]! });
    }),
  reopenClosed: () => {
    if (get().closed.length === 0) return;
    tabReopen()
      .then((id) => set((s) => (id === null ? { closed: s.closed.slice(0, -1) } : reopenTab(s, id))))
      .catch(() => set((s) => ({ closed: s.closed.slice(0, -1) })));
  },
  ungroupTab: (id) => set((s) => moveToGroup(s, id, undefined)),
  toggle: (groupId) => set((s) => toggleGroup(s, groupId)),
  rename: (groupId, name) => set((s) => editGroup(s, groupId, { name })),
  recolor: (groupId, color) => set((s) => editGroup(s, groupId, { color })),
}));

export const openDialog = () => void docOpen();
const TILE_SLOTS = 2;
let tilesBusy = 0;
const tilesWaiting: (() => void)[] = [];
const nextTile = () => {
  while (tilesBusy < TILE_SLOTS && tilesWaiting.length) tilesWaiting.pop()!();
};
// REQ-NFR-30: the engine renders one tile at a time, so newest requests go first and dead ones never reach it.
export function loadTile(doc: number, rev: number, page: number, scale: number, x: number, y: number, annotations = true, live: () => boolean = () => true): Promise<ImageData | null> {
  return new Promise((resolve) => {
    tilesWaiting.push(() => {
      if (!live()) return resolve(null);
      tilesBusy++;
      fetchTile(doc, rev, page, scale, x, y, annotations)
        .catch(() => null)
        .then((img) => {
          tilesBusy--;
          resolve(img);
          nextTile();
        });
    });
    nextTile();
  });
}
export const loadLinks = docLinks;
export const loadTextWords = docTextWords;
export function openLink(uri: string) {
  const t = (k: Key) => translate(useStore.getState().locale, k);
  return openUri(uri, t("link.confirm"), [t("link.open"), t("link.always"), t("unsaved.cancel")]);
}
export const loadOutline = docOutline;
export function applyMarkup(doc: number, page: number, region: [number, number, number, number]) {
  const kind = useStore.getState().tool;
  if (kind === "highlight" || kind === "underline" || kind === "strikeout") return docMarkup(doc, page, kind, region, useStore.getState().style.rgb ?? markupColor[kind]).catch(() => undefined);
}
const textSpans = (sel: TextSel) => Promise.all(pageRanges(sel).map(({ page, start, end }) => docTextSpan(sel.doc, page, start, end).then((span) => ({ page, ...span }))));
const announceText = (key: Key, vars: Record<string, number>) => {
  const { locale } = useStore.getState();
  useStore.setState({ announce: Object.entries(vars).reduce((t, [k, v]) => t.replace(`{${k}}`, String(v)), translate(locale, key)) });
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
  const hit = (await docAnnotations(doc).catch(() => [])).filter((a) => a.page === page && a.editable && markupTypes.includes(a.kind) && x >= a.rect[0] && x <= a.rect[0] + a.rect[2] && y >= a.rect[1] && y <= a.rect[1] + a.rect[3]).pop();
  if (hit) useStore.setState({ markComment: toComment(doc, hit) });
}
const inRect = (r: AnnotationItem["rect"], [x = 0, y = 0]: number[]) => x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];
export const loadNotes = (doc: number, page: number) =>
  docAnnotations(doc).then((all) => {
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
  let last = -1;
  for (const { page, rects } of await textSpans(sel).catch(() => [])) {
    if (!rects.length) continue;
    if ((await docMarkupRects(sel.doc, page, kind, rects, rgb).then(() => true, () => false)) && last < 0) last = page;
  }
  if (last < 0 || useStore.getState().settings.commentOnMark === false) return;
  const made = (await docAnnotations(sel.doc).catch(() => [])).filter((a) => a.page === last && a.editable && a.kind === markupType[kind]).pop();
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
export const setTitle = (title: string) => void setWindowTitle(title).catch(() => undefined);
export const saveMeta = (values: string[]) => {
  const { active } = useStore.getState();
  useStore.setState({ meta: null, props: null });
  if (active !== null) void docSetMetadata(active, values.slice(0, 4)).catch(() => undefined);
};
export type { FormField } from "../platform/ipc";
let formFields: { doc: number; rev: number; pages: Promise<FormField[][]> } | null = null;
export function loadFields(doc: number, rev: number, page: number): Promise<FormField[]> {
  if (formFields?.doc !== doc || formFields.rev !== rev) {
    const pages = docFormFields(doc);
    formFields = { doc, rev, pages };
    pages.catch(() => {
      if (formFields?.pages === pages) formFields = null;
    });
  }
  return formFields.pages.then((p) => p[page] ?? []);
}
export const setField = (doc: number, id: number, value: string) => void docFormSet(doc, id, value).catch(() => undefined);
export const resetForm = (doc: number) => void docFormReset(doc).catch(() => undefined);
export function flattenForm(doc: number) {
  useStore.setState({ flattenAsk: null });
  void docFormFlatten(doc).catch(() => undefined);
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
export type RedactMark = { page: number; rect: [number, number, number, number] };
export type RedactAsk = { doc: number; sanitize: boolean };
const sameMark = (a: RedactMark, b: RedactMark) => a.page === b.page && a.rect.every((v, i) => v === b.rect[i]);
function addMarks(doc: number, marks: RedactMark[]) {
  useStore.setState((s) => {
    const next = [...(s.redactMarks[doc] ?? [])];
    for (const m of marks) if (!next.some((n) => sameMark(n, m))) next.push(m);
    return next.length ? { redactMarks: { ...s.redactMarks, [doc]: next } } : {};
  });
}
function remapMarks(doc: number, pageOf: (page: number) => number | null) {
  useStore.setState((s) => {
    const next = (s.redactMarks[doc] ?? []).flatMap((m) => {
      const page = pageOf(m.page);
      return page === null ? [] : [{ page, rect: m.rect }];
    });
    return { redactMarks: next.length ? { ...s.redactMarks, [doc]: next } : withoutKey(s.redactMarks, doc) };
  });
}
const pageRange = (count: number) => Array.from({ length: count }, (_, i) => i);
function movePages(doc: number, moving: number[], to: number) {
  const count = useStore.getState().docs[doc]?.pages.length ?? 0;
  const rest = pageRange(count).filter((p) => !moving.includes(p));
  const order = [...rest.slice(0, to), ...pageRange(count).filter((p) => moving.includes(p)), ...rest.slice(to)];
  return docPagesMove(doc, moving, to).then(() => remapMarks(doc, (p) => order.indexOf(p))).catch(() => undefined);
}
function deletePages(doc: number, pages: number[]) {
  return docPagesDelete(doc, pages).then(() => {
    remapMarks(doc, (p) => (pages.includes(p) ? null : p - pages.filter((q) => q < p).length));
    useStore.setState({ picked: emptyPick });
  }).catch(() => undefined);
}
function rotatePages(doc: number, pages: number[], edit: "rotateCw" | "rotateCcw") {
  return docPageEdit(doc, pages, edit).then(() => remapMarks(doc, (p) => (pages.includes(p) ? null : p))).catch(() => undefined);
}
function insertBlankPage(doc: number, at: number) {
  return docPagesInsertBlank(doc, at).then(() => remapMarks(doc, (p) => (p >= at ? p + 1 : p))).catch(() => undefined);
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
    useStore.setState({ redactError: { key: "redact.failed", detail: String((e as { detail?: string }).detail ?? "") } });
    return;
  }
  useStore.setState((s) => ({ redactMarks: withoutKey(s.redactMarks, ask.doc), redactNotice: raster.length ? raster : null }));
  try {
    if (await docSaveAs(ask.doc, "-redacted")) await closeDoc(ask.doc);
  } catch (e) {
    useStore.setState({ redactError: { key: "redact.saveFailed", detail: String((e as { detail?: string }).detail ?? "") } });
  }
}
export const loadAnnotations = docAnnotations;
export const exportAnnotationsMarkdown = async (doc: number) => markdownExport("annotations.md", annotationsMarkdown(await docAnnotations(doc), (k) => translate(useStore.getState().locale, k)));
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
export const loadLanguage = () => languageGet();
export async function initLanguage() {
  const locale = resolveLocale(await languageGet(), navigator.language);
  useStore.setState({ locale });
}
export async function saveLanguage(language: string) {
  await languageSet(language);
  const locale = resolveLocale(language, navigator.language);
  useStore.setState({ locale });
}
// REQ-CFG-60, REQ-CFG-65
export function subscribeMenu(): () => void {
  const pending = onMenuCommand((id) => run(id));
  let last: unknown[] = [];
  const push = () => {
    const { locale, settings, active } = useStore.getState();
    const now = [locale, settings, active === null];
    if (now.every((v, i) => v === last[i])) return;
    last = now;
    const keys = Object.fromEntries(Object.entries(activeProfile(settings).shortcuts).flatMap(([id, k]) => (k[0] ? [[id, k[0]]] : [])));
    void menuSet(locale, keys, active === null ? Object.keys(commands).filter(needsDoc) : []).catch(() => undefined);
  };
  const refocus = () => {
    last = [];
    push();
  };
  push();
  const off = useStore.subscribe(push);
  window.addEventListener("focus", refocus);
  return () => {
    off();
    window.removeEventListener("focus", refocus);
    void pending.then((stop) => stop());
  };
}
export const loadAuthor = () => authorGet();
export const saveAuthor = (author: string) => authorSet(author);
export const loadEditorCommand = () => synctexEditorGet();
export const saveEditorCommand = (editor: string[]) => synctexEditorSet(editor, useStore.getState().locale);
export type { SessionStart } from "../platform/ipc";
export const loadSessionStart = () => sessionStartGet();
export const loadSettle = () => settleGet();
export const saveSettle = (ms: number) => settleSet(ms);
const clearConflict = (doc: number) => useStore.setState((st) => ({ conflict: Object.fromEntries(Object.entries(st.conflict).filter(([k]) => Number(k) !== doc)) }));
export const reloadFromDisk = (doc: number) => docReloadDisk(doc).then(() => { clearConflict(doc); clearMarks(doc); }, () => undefined);
export const keepEdits = clearConflict;
export const saveSessionStart = (mode: SessionStart) => sessionStartSet(mode);
export const exportProfileFile = (p: Profile) => settingsExport(`${p.name}.json`, exportProfile(p));

let cursor: { doc: number; page: number; x: number; y: number } | null = null;
export function setCursor(doc: number, page: number, x: number, y: number) {
  cursor = { doc, page, x, y };
}

export function inverseSearch(doc: number, page: number, x: number, y: number) {
  void synctexInverse(doc, page, x, y).catch((e: { code: string; detail: string }) => useStore.setState({ synctexNotice: e }));
}
export const eraseAt =(doc: number, page: number, x: number, y: number) => {
  useStore.setState({ annotSel: null });
  void docAnnotationRemove(doc, page, x, y).catch(() => undefined);
};
export const moveAnnotation = (doc: number, page: number, at: number[], by: number[]) => void docAnnotationMove(doc, page, at, by).catch(() => undefined);
export const resizeAnnotation = (doc: number, page: number, at: number[], by: number[]) => void docAnnotationResize(doc, page, at, by).catch(() => undefined);
export const cancelOcr = () => void ocrCancel();
export type OcrAsk = { doc: number; available: string[]; langs: string[]; force: boolean };
export const openOcrAsk = (doc: number) =>
  void ocrLanguages()
    .then((available) => useStore.setState({ ocrAsk: { doc, available, langs: available.filter((l) => l === "eng" || l === "deu"), force: false } }))
    .catch(() => undefined);
export const allPages = (count: number) => Array.from({ length: count }, (_, i) => i);
// REQ-OCR-140
export function runOcr(doc: number, pages: number[], langs: string[], force: boolean) {
  useStore.setState({ ocr: { done: 0, total: pages.length }, ocrAsk: null });
  void docOcr(doc, pages, langs, force)
    .catch((e: unknown) => {
      const code = errorCode(e);
      if (code === "ocr.not_installed" || code === "ocr.language_missing") openComponents(code);
    })
    .finally(() => useStore.setState({ ocr: null }));
}
export const openComponents = (notice: string | null = null) => {
  useStore.setState({ componentsOpen: true, componentsNotice: notice, componentsError: null });
  void refreshComponents();
};
export const closeComponents = () => useStore.setState({ componentsOpen: false });
export const refreshComponents = () =>
  componentsStatus()
    .then((components) => useStore.setState({ components }))
    .catch((e: unknown) => useStore.setState({ componentsError: errorCode(e) }));
export function installComponents(ids: string[]) {
  if (ids.length === 0) return;
  useStore.setState({ componentsJob: { ids, id: ids[0]!, done: 0, total: 0 }, componentsError: null });
  componentsInstall(ids)
    .catch((e: unknown) => {
      const code = errorCode(e);
      useStore.setState({ componentsError: code === "component.cancelled" ? null : code });
    })
    .finally(() => {
      useStore.setState({ componentsJob: null });
      void refreshComponents();
    });
}
export function removeComponents(ids: string[]) {
  componentsRemove(ids)
    .catch((e: unknown) => useStore.setState({ componentsError: errorCode(e) }))
    .finally(() => void refreshComponents());
}
export const cancelComponents = () => void componentsCancel();
let signNoticed = false;
export const placeSignature = (doc: number, page: number, rect: number[], index: number) => {
  useStore.setState((st) => ({ tool: null, signNotice: st.signNotice || !signNoticed }));
  signNoticed = true;
  void docPlaceSignature(doc, page, rect, index).catch(() => undefined);
};
export const addSignature = (png: string) => void sigAdd(png).then((signatures) => useStore.setState({ signatures, signAdd: false })).catch(() => undefined);
export const removeSignature = (index: number) =>
  void sigRemove(index).then((signatures) => useStore.setState((s) => ({ signatures, signature: s.signature === index ? null : s.signature !== null && s.signature > index ? s.signature - 1 : s.signature, tool: s.signature === index && s.tool === "sign" ? null : s.tool }))).catch(() => undefined);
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
export const printNow = appPrint;
export function startPrint(doc: number, opts: PrintOptions, picked: number[], current: number) {
  const count = useStore.getState().docs[doc]?.pages.length ?? 0;
  const pages = printSequence(printPages(opts, count, picked, current), opts.copies, opts.collate);
  if (pages.length === 0) return;
  useStore.setState({ printAsk: null, printJob: { doc, pages, opts } });
}
export const loadRecent = recentList;
export const openRecent = recentOpen;

export async function unlockDoc(doc: number, password: string) {
  try {
    await docUnlock(doc, password);
    useStore.setState({ unlock: null });
  } catch (e) {
    const wrong = errorCode(e) === "pdf.password_required";
    useStore.setState((s) => (wrong && s.unlock ? { unlock: { ...s.unlock, wrong } } : { unlock: null }));
  }
}

let findSeq = 0;
export async function runSearch(query: string) {
  const s = useStore.getState();
  const doc = s.active;
  const seq = ++findSeq;
  if (doc === null || query === "") return useStore.setState({ find: null });
  const hits = await docSearch(doc, query, false).catch(() => [] as Hit[]);
  if (seq !== findSeq) return;
  const index = firstFrom(hits, useStore.getState().current);
  useStore.setState({ find: { doc, query, hits, index } });
  if (index >= 0) useStore.getState().jumpTo(hits[index]!.page);
}

export function stepHit(d: 1 | -1) {
  const f = useStore.getState().find;
  if (!f || f.hits.length === 0) return;
  const index = wrapIndex(f.index, f.hits.length, d);
  useStore.setState({ find: { ...f, index } });
  useStore.getState().jumpTo(f.hits[index]!.page);
}

export async function detachTab(id: number): Promise<boolean> {
  const s = useStore.getState();
  const view = id === s.active ? { page: s.current, zoom: s.zoom } : s.views[id];
  if (view) await docSetView(id, view.page, view.zoom).catch(() => undefined);
  const ok = await tabDetach(id).then(() => true, () => false);
  if (ok) useStore.getState().close(id);
  return ok;
}

// REQ-TAB-140
export async function moveTabToMain(id: number): Promise<boolean> {
  const s = useStore.getState();
  const view = id === s.active ? { page: s.current, zoom: s.zoom } : s.views[id];
  if (view) await docSetView(id, view.page, view.zoom).catch(() => undefined);
  return tabMove(id).then(() => true, () => false);
}

async function closeDetached(id: number) {
  if (await closeDoc(id)) await windowClose();
}

// REQ-PLT-120
export async function closeDoc(id: number): Promise<boolean> {
  const l = useStore.getState().locale;
  const t = (k: Key) => translate(l, k);
  const s = useStore.getState();
  const view = id === s.active ? { page: s.current, zoom: s.zoom } : s.views[id];
  if (view) await docSetView(id, view.page, view.zoom).catch(() => undefined);
  const ok = await docClose(id, t("unsaved.message"), [t("unsaved.save"), t("unsaved.discard"), t("unsaved.cancel")]).catch(() => false);
  if (ok) useStore.getState().close(id);
  return ok;
}

export async function closeGroup(groupId: string) {
  for (const id of groupTabIds(useStore.getState(), groupId)) if (!(await closeDoc(id))) return;
}

async function closeSecondary() {
  for (const tab of [...useStore.getState().tabs]) {
    if (!useStore.getState().dirty[tab.id]) continue;
    useStore.getState().activate(tab.id);
    if (!(await closeDoc(tab.id))) return;
  }
  await windowClose();
}

async function closeAll() {
  for (const tab of [...useStore.getState().tabs]) {
    if (!useStore.getState().dirty[tab.id]) continue;
    useStore.getState().activate(tab.id);
    if (!(await closeDoc(tab.id))) return;
  }
  await appQuit();
}

export function subscribeDocs(): () => void {
  const { upsert } = useStore.getState();
  const label = windowLabel();
  const detached = detachedDoc(label);
  const secondary = label.startsWith("win-");
  const restore = async (id: number) => {
    const v = await docView(id).catch(() => null);
    if (!v || useStore.getState().active !== id) return;
    useStore.getState().setZoom(v[1]);
    setTimeout(() => {
      if (useStore.getState().active === id) useStore.getState().goPage(v[0]);
    }, 150);
  };
  const opened = (d: DocInfo) => {
    upsert(d, true);
    void restore(d.id);
    void docSigned(d.id).then((on) => on && useStore.setState((st) => ({ signed: { ...st.signed, [d.id]: true } }))).catch(() => undefined);
  };
  const subs = [onDoc("doc:opened", opened), onDoc("doc:reloaded", (d) => upsert(d, false))];
  const flag = (key: "dirty" | "conflict", doc: number, on: boolean) =>
    useStore.setState((st) => ({ [key]: on ? { ...st[key], [doc]: true } : Object.fromEntries(Object.entries(st[key]).filter(([k]) => Number(k) !== doc)) }));
  subs.push(onDirty((d) => { flag("dirty", d.doc, d.dirty); if (!d.dirty) flag("conflict", d.doc, false); }));
  subs.push(onConflict((doc) => flag("conflict", doc, true)));
  subs.push(onFocusDoc((doc) => {
    if (!useStore.getState().tabs.some((t) => t.id === doc)) return;
    useStore.getState().activate(doc);
    void windowFocus().catch(() => undefined);
  }));
  subs.push(onTabIncoming((doc) => void tabAdopt(doc).then(opened, () => undefined)));
  subs.push(onCloseRequested(() => void (detached !== null ? closeDetached(detached) : secondary ? closeSecondary() : closeAll())));
  subs.push(onReloadFailed((d) => useStore.getState().markStale(d.doc)));
  subs.push(onSynctexTarget((t) => {
    useStore.getState().activate(t.doc);
    useStore.getState().goPage(t.page);
    showCurrentLater();
    useStore.setState({ synctex: t, synctexNotice: null });
    setTimeout(() => useStore.setState((st) => (st.synctex === t ? { synctex: null } : {})), 2000);
  }));
  subs.push(onSynctexError((e) => useStore.setState({ synctexNotice: e })));
  subs.push(onPasswordRequired((d) => useStore.setState({ unlock: { doc: d.doc, name: d.name, wrong: false } })));
  subs.push(onOpenFailed((e) => useStore.setState({ openError: e })));
  subs.push(onOcrProgress((p) => useStore.setState({ ocr: { done: p.done, total: p.total } })));
  subs.push(onComponentProgress((p) => useStore.setState((s) => ({ componentsJob: s.componentsJob && { ...s.componentsJob, id: p.id, done: p.done, total: p.total } }))));
  useStore.setState({ detachedWindow: detached !== null });
  void sigList().then((signatures) => useStore.setState({ signatures }));
  let stopped = false;
  let unsession = () => {};
  const start = async () => {
    if (detached !== null) {
      const info = await tabAdopt(detached);
      if (!stopped) opened(info);
      return;
    }
    if (secondary) return;
    const r = await appReady();
    if (stopped) return;
    if (r) applySession(r);
    else if (await sessionAskPending().catch(() => false)) useStore.setState({ sessionAsk: true });
    unsession = subscribeSession();
  };
  void Promise.all(subs).then(start);
  return () => {
    stopped = true;
    unsession();
    subs.forEach((p) => p.then((off) => off()));
  };
}

function applySession(r: SessionRestored) {
  const saved = Object.fromEntries(r.tabs.map((t) => [t.doc, { page: t.page, zoom: t.zoom }]));
  const target = r.active ?? r.tabs.at(-1)?.doc ?? null;
  useStore.setState((s) => {
    const views: Record<number, { page: number; zoom: number }> = { ...s.views, ...saved };
    const view = target === null ? undefined : views[target];
    if (target !== null) delete views[target];
    return {
      ...placeTabs(s, r.tabs.map((t) => ({ id: t.doc, groupId: t.group ?? undefined, pinned: t.pinned, title: t.status === "open" ? undefined : t.title, name: t.name })), r.groups),
      active: target ?? s.active,
      current: view?.page ?? s.current,
      zoom: view?.zoom ?? s.zoom,
      views,
      placeholders: { ...s.placeholders, ...Object.fromEntries(r.tabs.filter((t) => t.status !== "open").map((t) => [t.doc, { path: t.path, missing: t.status === "missing" }])) },
    };
  });
  showCurrentLater();
}

// REQ-TAB-113, REQ-TAB-114
export async function saveCloseGroup(groupId: string) {
  const s = useStore.getState();
  const group = s.groups.find((g) => g.id === groupId);
  if (!group) return;
  const layout = sessionLayout(s);
  await groupSave({ tabs: layout.tabs.filter((t) => t.group === groupId), groups: [group], active: null });
  await closeGroup(groupId);
  if (groupTabIds(useStore.getState(), groupId).length > 0) await groupSavedDelete(groupId);
}

export type { SavedGroup };
export const listSavedGroups = groupSavedList;
export const deleteSavedGroup = groupSavedDelete;

// REQ-TAB-114
export async function openSavedGroup(id: string) {
  const r = await groupSavedOpen(id).catch(() => null);
  if (r) applySession(r);
}

// REQ-TAB-164
export async function restoreLastSession() {
  useStore.setState({ sessionAsk: false });
  const r = await sessionRestoreLast().catch(() => null);
  if (r) applySession(r);
}

function sessionLayout(s: Store): SessionSave {
  return {
    tabs: s.tabs.map((t) => {
      const view = t.id === s.active ? { page: s.current, zoom: s.zoom } : s.views[t.id];
      return { doc: t.id, group: t.groupId ?? null, pinned: t.pinned ?? false, page: view?.page ?? 0, zoom: view?.zoom ?? s.zoom, name: t.name };
    }),
    groups: s.groups,
    active: s.active,
  };
}

function subscribeSession(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const unsave = useStore.subscribe((n, p) => {
    if (n.tabs === p.tabs && n.groups === p.groups && n.active === p.active && n.current === p.current && n.zoom === p.zoom && n.views === p.views) return;
    clearTimeout(timer);
    timer = setTimeout(() => void sessionSave(sessionLayout(useStore.getState())), 500);
  });
  return () => {
    unsave();
    clearTimeout(timer);
  };
}

export type Pdfa = { blockers: PdfaBlocker[]; ghostscript: boolean; unicode: boolean; removed: string[] | null; error: string | null };

const docFailed = (key: Key) => (e: unknown) => useStore.setState({ docError: { key, detail: String((e as { detail?: string }).detail ?? "") } });
const errorCode = (e: unknown) => (typeof e === "object" && e !== null && "code" in e ? String(e.code) : String(e));

export async function convertPdfa(ghostscript: boolean, confirmed = false) {
  const { active, pdfa } = useStore.getState();
  if (active === null || !pdfa) return;
  try {
    const removed = await docPdfaConvert(active, ghostscript, pdfa.unicode, confirmed);
    if (removed) useStore.setState({ pdfa: { ...pdfa, removed, error: null } });
  } catch (e) {
    useStore.setState({ pdfa: { ...pdfa, error: errorCode(e) } });
  }
}

async function checkPdfa(convert: boolean, unicode: boolean) {
  const { active } = useStore.getState();
  if (active === null) return;
  const report = await docPdfaCheck(active, unicode).catch((e: unknown) => ({ blockers: [], ghostscript: false, error: errorCode(e) }));
  useStore.setState({ pdfa: { removed: null, error: null, unicode, ...report } });
  if (convert && !report.blockers.some((b) => !b.removable)) await convertPdfa(false);
}

export const setPdfaLevel = (unicode: boolean) => void checkPdfa(false, unicode);

function movePicked(delta: number) {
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

export function commitSettings(change: (s: Settings) => Settings) {
  const settings = change(useStore.getState().settings);
  localStorage.setItem("settings", JSON.stringify(settings));
  useStore.setState({ settings });
}

const setUpdate = (update: Partial<UpdateState>) => useStore.setState((s) => ({ update: { ...s.update, ...update } }));
// REQ-PLT-60
export async function checkForUpdates(manual: boolean) {
  const { settings, update } = useStore.getState();
  if (!manual && !settings.update_check) return;
  if (update.phase === "checking" || update.phase === "downloading") return;
  setUpdate({ phase: "checking" });
  try {
    const found = await updateCheck();
    setUpdate(found ? { phase: "available", version: found.version, notes: found.notes, progress: null } : { phase: manual ? "upToDate" : "idle" });
  } catch {
    setUpdate({ phase: manual ? "error" : "idle" });
  }
}
export async function installUpdate() {
  setUpdate({ phase: "downloading", progress: null });
  try {
    await updateInstall((progress) => setUpdate({ progress }));
    await updateRelaunch();
  } catch {
    setUpdate({ phase: "error", progress: null });
  }
}
export const dismissUpdate = () => setUpdate({ phase: "idle", progress: null });

function fit(whole: boolean) {
  const s = useStore.getState();
  const page = s.active === null ? undefined : s.docs[s.active]?.pages[s.current];
  const view = document.querySelector<HTMLElement>("main.view");
  if (!page || !view) return;
  const style = getComputedStyle(view);
  const width = view.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
  const height = view.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
  s.setZoom(whole ? fitPage(width, height, page.width, page.height) : fitWidth(width, page.width));
}

export const fitPresentation = () => fit(true);

// REQ-VIW-212
export async function enterPresentation() {
  if (useStore.getState().active === null || useStore.getState().presentation) return;
  const fullscreen = await isFullscreen().catch(() => false);
  const now = useStore.getState();
  if (now.active === null || now.presentation) return;
  useStore.setState({ presentation: { doc: now.active, mode: now.mode, returnMode: now.returnMode, zoom: now.zoom, current: now.current, fullscreen }, mode: "single" });
  await keepDisplayAwake(true).catch(() => undefined);
  await setFullscreen(true).catch(() => undefined);
}

export async function leavePresentation() {
  const p = useStore.getState().presentation;
  if (!p) return;
  useStore.setState({ presentation: null, mode: p.mode, returnMode: p.returnMode, zoom: p.zoom });
  setTimeout(() => {
    const st = useStore.getState();
    if (st.active === p.doc) st.goPage(p.current);
  }, 0);
  await keepDisplayAwake(false).catch(() => undefined);
  await setFullscreen(p.fullscreen).catch(() => undefined);
}

export function run(id: string) {
  const s = useStore.getState();
  const go = (d: 1 | -1) => {
    const next = adjacentTab(s, d);
    if (next !== undefined) s.activate(next);
  };
  const printWith = (source: PageSource) => {
    if (s.active === null) return;
    useStore.setState({ printAsk: { doc: s.active, opts: { ...defaultPrintOptions, source }, picked: s.picked.pages, current: s.current } });
  };
  const activeGroup = s.tabs.find((x) => x.id === s.active)?.groupId;
  const actions: Record<string, () => void> = {
    open: openDialog,
    select: () => useStore.setState({ tool: toggleTool(s.tool, "select") }),
    ...Object.fromEntries(shapeKinds.map((k) => [k, () => useStore.setState({ tool: toggleTool(s.tool, k) })])),
    ocr: () => s.active !== null && s.ocr === null && openOcrAsk(s.active),
    "ocr.components": () => openComponents(),
    metadata: () => s.active !== null && void Promise.all([docMetadata(s.active), docProperties(s.active)]).then(([meta, props]) => useStore.setState({ meta, props })).catch(() => undefined),
    "doc.showXmp": () => s.active !== null && void docXmp(s.active).then((xmp) => useStore.setState({ xmp })).catch(() => undefined),
    "help.about": () => useStore.setState({ aboutOpen: true }),
    "help.checkUpdates": () => void checkForUpdates(true),
    pdfaCheck: () => void checkPdfa(false, false),
    pdfaConvert: () => void checkPdfa(true, false),
    redact: () => useStore.setState({ tool: toggleTool(s.tool, "redact") }),
    "redact.markText": () => useStore.setState({ tool: toggleTool(s.tool, "redact.markText") }),
    "redact.markMatches": markMatches,
    "redact.apply": askRedact,
    "form.reset": () => s.active !== null && resetForm(s.active),
    "form.flatten": () => s.active !== null && useStore.setState({ flattenAsk: s.active }),
    "ribbon.sign": () => useStore.setState({ ribbon: "sign" }),
    move: () => useStore.setState({ tool: toggleTool(s.tool, "move") }),
    resize: () => useStore.setState({ tool: toggleTool(s.tool, "resize") }),
    eraser: () => useStore.setState({ tool: toggleTool(s.tool, "eraser") }),
    style: () => useStore.setState({ tool: toggleTool(s.tool, "style") }),
    highlight: () => useStore.setState({ tool: toggleTool(s.tool, "highlight") }),
    underline: () => useStore.setState({ tool: toggleTool(s.tool, "underline") }),
    strikeout: () => useStore.setState({ tool: toggleTool(s.tool, "strikeout") }),
    rotateCw: () => s.active !== null && void rotatePages(s.active, target(s.picked.pages, s.current), "rotateCw"),
    rotateCcw: () => s.active !== null && void rotatePages(s.active, target(s.picked.pages, s.current), "rotateCcw"),
    deletePage: () => s.active !== null && void deletePages(s.active, target(s.picked.pages, s.current)),
    movePageUp: () => s.active !== null && void movePicked(-1),
    movePageDown: () => s.active !== null && void movePicked(1),
    insertBlank: () => s.active !== null && void insertBlankPage(s.active, s.current + 1),
    insertPages: () => s.active !== null && void docPagesInsertFiles(s.active, s.current + 1).then((ok) => ok && clearMarks(s.active!)).catch(() => undefined),
    mergeFiles: () => void filesMerge().catch(() => undefined),
    movePageTo: () => s.active !== null && useStore.setState({ pageAsk: "movePageTo" }),
    splitEvery: () => s.active !== null && useStore.setState({ pageAsk: "splitEvery" }),
    extractPages: () => s.active !== null && void docPagesExtract(s.active, target(s.picked.pages, s.current)).catch(() => undefined),
    splitDoc: () => s.active !== null && void docPagesSplit(s.active, splitGroups(s.docs[s.active]?.pages.length ?? 0, s.picked.pages)).catch(() => undefined),
    "file.print": () => printWith(s.picked.pages.length > 1 ? "selected" : "all"),
    "file.printSelection": () => printWith("selected"),
    copy: () => void copySelection(),
    liveReload: () => {
      const id = s.active;
      if (id === null) return;
      const off = !s.liveOff[id];
      void docLiveSet(id, !off).then(() => useStore.setState((st) => ({ liveOff: off ? { ...st.liveOff, [id]: true } : Object.fromEntries(Object.entries(st.liveOff).filter(([k]) => Number(k) !== id)) }))).catch(() => undefined);
    },
    save: () => s.active !== null && void docSave(s.active).catch(docFailed("doc.saveFailed")),
    saveAs: () => s.active !== null && void docSaveAs(s.active).then((ok) => ok && closeDoc(s.active!), docFailed("doc.saveFailed")),
    redo: () => s.active !== null && void docRedo(s.active).then(() => clearMarks(s.active!), docFailed("doc.redoFailed")),
    undo: () => s.active !== null && void docUndo(s.active).then(() => clearMarks(s.active!), docFailed("doc.undoFailed")),
    "tab.new": openDialog,
    "tab.reopenClosed": () => s.reopenClosed(),
    "session.restore": () => void restoreLastSession(),
    "tab.close": () => {
      const t = s.tabs.find((x) => x.id === s.active);
      if (!t) void windowClose();
      else if (!t.pinned) void closeDoc(t.id);
    },
    "tab.pin": () => s.active !== null && s.pin(s.active, !s.tabs.find((x) => x.id === s.active)?.pinned),
    "window.new": () => void windowNew(),
    "tab.detach": () => s.active !== null && void detachTab(s.active),
    "group.openSaved": () => useStore.setState({ groupEdit: { mode: "saved", tab: -1 } }),
    "group.saveClose": () => activeGroup !== undefined && void saveCloseGroup(activeGroup),
    "group.new": () => s.active !== null && s.groupTab(s.active),
    "group.collapse": () => activeGroup !== undefined && s.toggle(activeGroup),
    "group.rename": () => activeGroup !== undefined && s.active !== null && useStore.setState({ groupEdit: { mode: "rename", tab: s.active } }),
    "group.setColor": () => activeGroup !== undefined && s.active !== null && useStore.setState({ groupEdit: { mode: "color", tab: s.active } }),
    "tab.moveToGroup": () => s.active !== null && useStore.setState({ groupEdit: { mode: "move", tab: s.active } }),
    zoomIn: () => s.setZoom(zoomIn(s.zoom)),
    theme: s.cycleTheme,
    "view.invertPages": () => {
      localStorage.setItem("invertPages", s.invertPages ? "0" : "1");
      useStore.setState({ invertPages: !s.invertPages });
    },
    find: () => useStore.setState({ findOpen: true }),
    findNext: () => stepHit(1),
    findPrev: () => stepHit(-1),
    outline: () => useStore.setState({ sidebar: true, panel: s.panel === "outline" && s.sidebar ? "thumbs" : "outline" }),
    "annot.exportMarkdown": () => s.active !== null && void exportAnnotationsMarkdown(s.active).catch(() => undefined),
    annotations: () => useStore.setState({ sidebar: true, panel: s.panel === "annotations" && s.sidebar ? "thumbs" : "annotations" }),
    sidebar: () => useStore.setState({ sidebar: !s.sidebar }),
    viewMode: () => s.setMode(nextMode(s.mode)),
    ...Object.fromEntries(viewModes.map((m) => [`view.${m}`, () => s.setMode(m)])),
    back: () => {
      const r = goBack(s.history, s.current);
      if (r) { s.goPage(r.page); useStore.setState({ history: r.h }); }
    },
    forward: () => {
      const r = goForward(s.history, s.current);
      if (r) { s.goPage(r.page); useStore.setState({ history: r.h }); }
    },
    prevPage: () => s.goPage(s.current - 1),
    nextPage: () => s.goPage(s.current + 1),
    zoomOut: () => s.setZoom(zoomOut(s.zoom)),
    "tab.next": () => go(1),
    "tab.prev": () => go(-1),
    firstPage: () => s.goPage(0),
    lastPage: () => s.goPage((s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0)) - 1),
    fitWidth: () => fit(false),
    fitPage: () => fit(true),
    presentation: () => void (s.presentation ? leavePresentation() : enterPresentation()),
    settings: () => useStore.setState({ settingsOpen: true }),
    "settings.reset": () => commitSettings(() => defaultSettings()),
    "synctex.setEditor": () => useStore.setState({ settingsOpen: true, settingsFocus: "synctex" }),
    "synctex.inverseAtCursor": () => {
      const c = cursor;
      if (c && c.doc === s.active) inverseSearch(c.doc, c.page, c.x, c.y);
    },
  };
  actions[id]?.();
}
