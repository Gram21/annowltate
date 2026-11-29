import { create } from "zustand";
import { clampZoom, zoomIn, zoomOut } from "../model/zoom";
import { nextTheme, parseTheme, type Theme } from "../model/theme";
import { clampPage, nextMode, type ViewMode } from "../model/views";
import { emptyHistory, goBack, goForward, jump, type History } from "../model/history";
import { firstFrom, wrapIndex, type Hit } from "../model/search";
import { markupColor, toggleTool, type Tool } from "../model/markup";
import { translate, type Key } from "../model/i18n";
import { DocInfo } from "../model/doc";
import { appQuit, appPrintAsk, docRedo, docSave, docSaveAs, onCloseRequested, onConflict, onDirty, appPrint, docPageEdit, docText, docUndo, docMarkup, tabReopen, recentList, recentOpen, appReady, docSetView, docView, docClose, docLinks, docOutline, docSearch, openUri, docOpen, fetchTile, onDoc, onReloadFailed } from "../platform/ipc";
import { addTab, closeTab, editGroup, emptyTabs, moveToGroup, newGroup, pinTab, toggleGroup, updateTab, type TabsState } from "../model/tabs";

type Store = TabsState & {
  docs: Record<number, DocInfo>;
  stale: Record<number, true>;
  dirty: Record<number, true>;
  conflict: Record<number, true>;
  markStale: (id: number) => void;
  locale: string;
  zoom: number;
  theme: Theme;
  mode: ViewMode;
  returnMode: ViewMode;
  current: number;
  sidebar: boolean;
  setCurrent: (page: number) => void;
  setMode: (m: ViewMode) => void;
  openFromGrid: (page: number) => void;
  goPage: (page: number) => void;
  panel: "thumbs" | "outline";
  tool: Tool | null;
  printing: boolean;
  printAnnotations: boolean;
  find: { doc: number; query: string; hits: Hit[]; index: number } | null;
  findOpen: boolean;
  history: History;
  jumpTo: (page: number) => void;
  cycleTheme: () => void;
  setZoom: (z: number) => void;
  upsert: (info: DocInfo, isNew: boolean) => void;
  close: (id: number) => void;
  activate: (id: number) => void;
  pin: (id: number, pinned: boolean) => void;
  groupTab: (id: number) => void;
  ungroupTab: (id: number) => void;
  toggle: (groupId: string) => void;
  rename: (groupId: string, name: string) => void;
};

const COLORS = ["#3d7a9c", "#e8823f", "#6aa84f", "#a64d79", "#c9a227"];

export const useStore = create<Store>((set, get) => ({
  ...emptyTabs,
  docs: {},
  stale: {},
  dirty: {},
  conflict: {},
  markStale: (id) => set((s) => ({ stale: { ...s.stale, [id]: true } })),
  locale: navigator.language,
  zoom: 1,
  mode: "continuous",
  returnMode: "continuous",
  current: 0,
  sidebar: true,
  setCurrent: (current) => set({ current }),
  setMode: (mode) => set((s) => ({ mode, returnMode: mode === "grid" ? s.returnMode : mode })),
  openFromGrid: (page) => set((s) => ({ mode: s.returnMode, current: page })),
  panel: "thumbs",
  tool: null,
  printing: false,
  printAnnotations: true,
  find: null,
  findOpen: false,
  history: emptyHistory,
  jumpTo: (page) => {
    const from = get().current;
    get().goPage(page);
    set((s) => ({ history: jump(s.history, from, s.current) }));
  },
  goPage: (page) => {
    const s = get();
    const count = s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0);
    const current = clampPage(page, count);
    set({ current });
    document.getElementById(`page-${current}`)?.scrollIntoView({ block: "start" });
  },
  // ponytail: localStorage until the config crate stores settings; add a Rust-side settings file then
  theme: parseTheme(localStorage.getItem("theme")),
  cycleTheme: () =>
    set((s) => {
      const theme = nextTheme(s.theme);
      localStorage.setItem("theme", theme);
      return { theme };
    }),
  setZoom: (z) => set({ zoom: clampZoom(z) }),
  upsert: (info, isNew) =>
    set((s) => ({
      ...(isNew ? addTab(s, { id: info.id, title: info.title }) : updateTab(s, info.id, info.title)),
      docs: { ...s.docs, [info.id]: info },
      stale: Object.fromEntries(Object.entries(s.stale).filter(([k]) => Number(k) !== info.id)),
    })),
  close: (id) =>
    set((s) => {
      const { [id]: _gone, ...docs } = s.docs;
      return { ...closeTab(s, id), docs };
    }),
  activate: (id) => set({ active: id }),
  pin: (id, pinned) => set((s) => pinTab(s, id, pinned)),
  groupTab: (id) =>
    set((s) => {
      const gid = crypto.randomUUID();
      return newGroup(s, [id], { id: gid, name: `Group ${s.groups.length + 1}`, color: COLORS[s.groups.length % COLORS.length]! });
    }),
  ungroupTab: (id) => set((s) => moveToGroup(s, id, undefined)),
  toggle: (groupId) => set((s) => toggleGroup(s, groupId)),
  rename: (groupId, name) => set((s) => editGroup(s, groupId, { name })),
}));

export const openDialog = () => void docOpen();
export const loadTile = fetchTile;
export const loadLinks = docLinks;
export function openLink(uri: string) {
  const t = (k: Key) => translate(useStore.getState().locale, k);
  return openUri(uri, t("link.confirm"), [t("link.open"), t("link.always"), t("unsaved.cancel")]);
}
export const loadOutline = docOutline;
export function applyMarkup(doc: number, page: number, region: [number, number, number, number]) {
  const kind = useStore.getState().tool;
  if (kind === "select") void docText(doc, page, region).then((t) => (t ? navigator.clipboard.writeText(t) : undefined)).catch(() => undefined);
  else if (kind) void docMarkup(doc, page, kind, region, markupColor[kind]).catch(() => undefined);
}
export const printNow = appPrint;
export const loadRecent = recentList;
export const openRecent = recentOpen;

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
  if (index >= 0) useStore.getState().goPage(hits[index]!.page);
}

export function stepHit(d: 1 | -1) {
  const f = useStore.getState().find;
  if (!f || f.hits.length === 0) return;
  const index = wrapIndex(f.index, f.hits.length, d);
  useStore.setState({ find: { ...f, index } });
  useStore.getState().goPage(f.hits[index]!.page);
}

export async function closeDoc(id: number): Promise<boolean> {
  const l = useStore.getState().locale;
  const t = (k: Key) => translate(l, k);
  const ok = await docClose(id, t("unsaved.message"), [t("unsaved.save"), t("unsaved.discard"), t("unsaved.cancel")]).catch(() => false);
  if (ok) useStore.getState().close(id);
  return ok;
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
  const restore = async (id: number) => {
    const v = await docView(id).catch(() => null);
    if (!v) return;
    useStore.getState().setZoom(v[1]);
    setTimeout(() => useStore.getState().goPage(v[0]), 150);
  };
  const subs = [onDoc("doc:opened", (d) => { upsert(d, true); void restore(d.id); }), onDoc("doc:reloaded", (d) => upsert(d, false))];
  const flag = (key: "dirty" | "conflict", doc: number, on: boolean) =>
    useStore.setState((st) => ({ [key]: on ? { ...st[key], [doc]: true } : Object.fromEntries(Object.entries(st[key]).filter(([k]) => Number(k) !== doc)) }));
  subs.push(onDirty((d) => { flag("dirty", d.doc, d.dirty); if (!d.dirty) flag("conflict", d.doc, false); }));
  subs.push(onConflict((doc) => flag("conflict", doc, true)));
  subs.push(onCloseRequested(() => void closeAll()));
  subs.push(onReloadFailed((d) => useStore.getState().markStale(d.doc)));
  void Promise.all(subs).then(appReady);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const unsave = useStore.subscribe((n, p) => {
    if (n.active === null || n.active !== p.active || (n.current === p.current && n.zoom === p.zoom)) return;
    clearTimeout(timer);
    timer = setTimeout(() => void docSetView(n.active!, n.current, n.zoom), 500);
  });
  return () => {
    unsave();
    clearTimeout(timer);
    subs.forEach((p) => p.then((off) => off()));
  };
}

export function run(id: string) {
  const s = useStore.getState();
  const i = s.tabs.findIndex((x) => x.id === s.active);
  const go = (d: number) => s.tabs.length && s.activate(s.tabs[(i + d + s.tabs.length) % s.tabs.length]!.id);
  const actions: Record<string, () => void> = {
    open: openDialog,
    select: () => useStore.setState({ tool: toggleTool(s.tool, "select") }),
    highlight: () => useStore.setState({ tool: toggleTool(s.tool, "highlight") }),
    underline: () => useStore.setState({ tool: toggleTool(s.tool, "underline") }),
    strikeout: () => useStore.setState({ tool: toggleTool(s.tool, "strikeout") }),
    rotateCw: () => s.active !== null && void docPageEdit(s.active, s.current, "rotateCw"),
    rotateCcw: () => s.active !== null && void docPageEdit(s.active, s.current, "rotateCcw"),
    deletePage: () => s.active !== null && void docPageEdit(s.active, s.current, "delete").catch(() => undefined),
    print: () => {
      if (s.active === null) return;
      const t = (k: Key) => translate(s.locale, k);
      void appPrintAsk(t("print.message"), [t("print.with"), t("print.without"), t("unsaved.cancel")]).then(
        (annotations) => annotations !== null && useStore.setState({ printing: true, printAnnotations: annotations }),
      );
    },
    save: () => s.active !== null && void docSave(s.active),
    saveAs: () => s.active !== null && void docSaveAs(s.active).then((ok) => ok && closeDoc(s.active!)),
    redo: () => s.active !== null && void docRedo(s.active),
    undo: () => s.active !== null && void docUndo(s.active),
    reopenTab: () => void tabReopen(),
    closeTab: () => s.active !== null && closeDoc(s.active),
    zoomIn: () => s.setZoom(zoomIn(s.zoom)),
    theme: s.cycleTheme,
    find: () => useStore.setState({ findOpen: true }),
    findNext: () => stepHit(1),
    findPrev: () => stepHit(-1),
    outline: () => useStore.setState({ sidebar: true, panel: s.panel === "outline" && s.sidebar ? "thumbs" : "outline" }),
    sidebar: () => useStore.setState({ sidebar: !s.sidebar }),
    viewMode: () => s.setMode(nextMode(s.mode)),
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
    nextTab: () => go(1),
    prevTab: () => go(-1),
  };
  actions[id]?.();
}
