import { create } from "zustand";
import { emptyHistory, jump } from "../model/history";
import { format } from "../model/i18n";
import { defaultStyle } from "../model/markup";
import { dropSlot, emptyPick, pick, target } from "../model/pages";
import { parseSettings } from "../model/profiles";
import { addTab, closeTab, dropTab, editGroup, emptyTabs, groupTabIds, moveTab, moveToGroup, newGroup, pinTab, renameTab, reopenTab, sortTabs, toggleGroup, updateTab, type TabsState } from "../model/tabs";
import { nextTheme, parseTheme } from "../model/theme";
import { clampPage } from "../model/views";
import { clampZoom } from "../model/zoom";
import { docPagesMove, tabLoad, tabRelocate, tabReopen } from "../platform/ipc";
import { readStorage, writeStorage } from "../platform/storage";
import { allPages, dropDocState, notifyDocClosed, remapMarksIn, showDestination, switchTo, withoutKey } from "./helpers";
import type { Placeholder, Store } from "./types";

export const COLORS = ["#3d7a9c", "#e8823f", "#6aa84f", "#a64d79", "#c9a227"];

export const showCurrentLater = () => setTimeout(() => useStore.getState().goPage(useStore.getState().current), 0);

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
    const doc = s.active;
    const moving = target(s.picked.pages, s.current);
    const to = dropSlot(moving, before);
    const count = s.docs[doc]?.pages.length ?? 0;
    const rest = allPages(count).filter((p) => !moving.includes(p));
    const order = [...rest.slice(0, to), ...allPages(count).filter((p) => moving.includes(p)), ...rest.slice(to)];
    set({ picked: emptyPick });
    void docPagesMove(doc, moving, to)
      .then(() => set((st) => ({ redactMarks: remapMarksIn(st.redactMarks, doc, (p) => order.indexOf(p)) })))
      .catch(() => undefined);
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
  update: { phase: "idle", version: "", currentVersion: "", notes: "", releaseNotes: [], notesStatus: "idle", progress: null },
  updateDetailsOpen: false,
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
  ribbonHidden: readStorage("ribbonHidden") === "1",
  setRibbonHidden: (ribbonHidden) => {
    writeStorage("ribbonHidden", ribbonHidden ? "1" : "0");
    set({ ribbonHidden });
  },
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
    if (top) requestAnimationFrame(() => showDestination(get().current, top, get().zoom));
  },
  goPage: (page) => {
    const s = get();
    const count = s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0);
    const current = clampPage(page, count);
    set({ current, annotSel: current === s.current ? s.annotSel : null });
    document.getElementById(`page-${current}`)?.scrollIntoView({ block: "start" });
  },
  // ponytail: localStorage until the config crate stores settings; add a Rust-side settings file then
  theme: parseTheme(readStorage("theme")),
  invertPages: readStorage("invertPages") === "1",
  settings: parseSettings(readStorage("settings")),
  settingsOpen: false,
  settingsFocus: null,
  cycleTheme: () =>
    set((s) => {
      const theme = nextTheme(s.theme);
      writeStorage("theme", theme);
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
      stale: withoutKey(s.stale, info.id),
      reloaded: !isNew && info.id !== s.active ? { ...s.reloaded, [info.id]: true as const } : s.reloaded,
    })),
  close: (id) => {
    const before = get().active;
    set((s) => {
      const next = closeTab(s, id);
      const switched = switchTo(s, next.active);
      return { ...next, ...switched, ...dropDocState({ ...s, ...switched }, id) };
    });
    notifyDocClosed(id);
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
  drop: (id, targetId, after, outside) => set((s) => dropTab(s, id, targetId, after, outside)),
  ungroupAll: (groupId) => set((s) => groupTabIds(s, groupId).reduce<TabsState>((acc, id) => moveToGroup(acc, id, undefined), s)),
  pin: (id, pinned) => set((s) => pinTab(s, id, pinned)),
  groupTab: (id) =>
    set((s) => {
      const gid = crypto.randomUUID();
      return newGroup(s, [id], { id: gid, name: format(s.locale, "group.defaultName", s.groups.length + 1), color: COLORS[s.groups.length % COLORS.length]! });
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
