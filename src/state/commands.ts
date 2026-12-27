import { goBack, goForward } from "../model/history";
import { shapeKinds, toggleTool } from "../model/markup";
import { splitGroups, target } from "../model/pages";
import { defaultPrintOptions, type PageSource } from "../model/print";
import { defaultSettings } from "../model/profiles";
import { adjacentTab } from "../model/tabs";
import { nextMode, viewModes } from "../model/views";
import { zoomIn, zoomOut } from "../model/zoom";
import {
  docLiveSet,
  docMetadata,
  docPagesExtract,
  docPagesInsertFiles,
  docPagesSplit,
  docProperties,
  docRedo,
  docSave,
  docSaveAs,
  docUndo,
  docXmp,
  filesMerge,
  windowClose,
  windowNew,
} from "../platform/ipc";
import { writeStorage } from "../platform/storage";
import { checkPdfa, enterPresentation, fit, getCursor, inverseSearch, leavePresentation, openComponents, openDialog, openOcrAsk, stepHit } from "./docs";
import {
  askRedact,
  clearMarks,
  copySelection,
  deletePages,
  exportAnnotationsMarkdown,
  insertBlankPage,
  markMatches,
  movePicked,
  resetForm,
  rotatePages,
} from "./editing";
import { docFailed, withoutKey } from "./helpers";
import { commitSettings } from "./settings";
import { useStore } from "./state";
import { closeDoc, detachTab, restoreLastSession, saveCloseGroup } from "./tabs";
import type { Store } from "./types";
import { checkForUpdates } from "./update";

const fail = (key: Parameters<typeof docFailed>[0]) => docFailed(key, useStore.setState);

const goTab = (s: Store, d: 1 | -1) => {
  const next = adjacentTab(s, d);
  if (next !== undefined) s.activate(next);
};

const printWith = (s: Store, source: PageSource) => {
  if (s.active === null) return;
  useStore.setState({ printAsk: { doc: s.active, opts: { ...defaultPrintOptions, source }, picked: s.picked.pages, current: s.current } });
};

const activeGroup = (s: Store) => s.tabs.find((x) => x.id === s.active)?.groupId;

const actions: Record<string, (s: Store) => void> = {
  open: () => openDialog(),
  select: (s) => useStore.setState({ tool: toggleTool(s.tool, "select") }),
  ...Object.fromEntries(shapeKinds.map((k) => [k, (s: Store) => useStore.setState({ tool: toggleTool(s.tool, k) })])),
  ocr: (s) => { if (s.active !== null && s.ocr === null) openOcrAsk(s.active); },
  "ocr.components": () => openComponents(),
  metadata: (s) => { if (s.active !== null) void Promise.all([docMetadata(s.active), docProperties(s.active)]).then(([meta, props]) => useStore.setState({ meta, props })).catch(() => undefined); },
  "doc.showXmp": (s) => { if (s.active !== null) void docXmp(s.active).then((xmp) => useStore.setState({ xmp })).catch(() => undefined); },
  "help.about": () => useStore.setState({ aboutOpen: true }),
  "help.checkUpdates": () => void checkForUpdates(true),
  pdfaCheck: () => void checkPdfa(false, false),
  pdfaConvert: () => void checkPdfa(true, false),
  redact: (s) => useStore.setState({ tool: toggleTool(s.tool, "redact") }),
  "redact.markText": (s) => useStore.setState({ tool: toggleTool(s.tool, "redact.markText") }),
  "redact.markMatches": () => markMatches(),
  "redact.apply": () => askRedact(),
  "form.reset": (s) => { if (s.active !== null) resetForm(s.active); },
  "form.flatten": (s) => { if (s.active !== null) useStore.setState({ flattenAsk: s.active }); },
  "ribbon.sign": () => useStore.setState({ ribbon: "sign" }),
  move: (s) => useStore.setState({ tool: toggleTool(s.tool, "move") }),
  resize: (s) => useStore.setState({ tool: toggleTool(s.tool, "resize") }),
  eraser: (s) => useStore.setState({ tool: toggleTool(s.tool, "eraser") }),
  style: (s) => useStore.setState({ tool: toggleTool(s.tool, "style") }),
  highlight: (s) => useStore.setState({ tool: toggleTool(s.tool, "highlight") }),
  underline: (s) => useStore.setState({ tool: toggleTool(s.tool, "underline") }),
  strikeout: (s) => useStore.setState({ tool: toggleTool(s.tool, "strikeout") }),
  rotateCw: (s) => { if (s.active !== null) void rotatePages(s.active, target(s.picked.pages, s.current), "rotateCw"); },
  rotateCcw: (s) => { if (s.active !== null) void rotatePages(s.active, target(s.picked.pages, s.current), "rotateCcw"); },
  deletePage: (s) => { if (s.active !== null) void deletePages(s.active, target(s.picked.pages, s.current)); },
  movePageUp: (s) => { if (s.active !== null) void movePicked(-1); },
  movePageDown: (s) => { if (s.active !== null) void movePicked(1); },
  insertBlank: (s) => { if (s.active !== null) void insertBlankPage(s.active, s.current + 1); },
  insertPages: (s) => { if (s.active !== null) void docPagesInsertFiles(s.active, s.current + 1).then((ok) => ok && clearMarks(s.active!)).catch(() => undefined); },
  mergeFiles: () => void filesMerge().catch(() => undefined),
  movePageTo: (s) => { if (s.active !== null) useStore.setState({ pageAsk: "movePageTo" }); },
  splitEvery: (s) => { if (s.active !== null) useStore.setState({ pageAsk: "splitEvery" }); },
  extractPages: (s) => { if (s.active !== null) void docPagesExtract(s.active, target(s.picked.pages, s.current)).catch(() => undefined); },
  splitDoc: (s) => { if (s.active !== null) void docPagesSplit(s.active, splitGroups(s.docs[s.active]?.pages.length ?? 0, s.picked.pages)).catch(() => undefined); },
  "file.print": (s) => printWith(s, s.picked.pages.length > 1 ? "selected" : "all"),
  "file.printSelection": (s) => printWith(s, "selected"),
  copy: () => void copySelection(),
  liveReload: (s) => {
    const id = s.active;
    if (id === null) return;
    const off = !s.liveOff[id];
    void docLiveSet(id, !off).then(() => useStore.setState((st) => ({ liveOff: off ? { ...st.liveOff, [id]: true } : withoutKey(st.liveOff, id) }))).catch(() => undefined);
  },
  save: (s) => { if (s.active !== null) void docSave(s.active).catch(fail("doc.saveFailed")); },
  saveAs: (s) => { if (s.active !== null) void docSaveAs(s.active).then((ok) => ok && closeDoc(s.active!), fail("doc.saveFailed")); },
  redo: (s) => { if (s.active !== null) void docRedo(s.active).then(() => clearMarks(s.active!), fail("doc.redoFailed")); },
  undo: (s) => { if (s.active !== null) void docUndo(s.active).then(() => clearMarks(s.active!), fail("doc.undoFailed")); },
  "tab.new": () => openDialog(),
  "tab.reopenClosed": (s) => s.reopenClosed(),
  "session.restore": () => void restoreLastSession(),
  "tab.close": (s) => {
    const t = s.tabs.find((x) => x.id === s.active);
    if (!t) void windowClose();
    else if (!t.pinned) void closeDoc(t.id);
  },
  "tab.pin": (s) => { if (s.active !== null) s.pin(s.active, !s.tabs.find((x) => x.id === s.active)?.pinned); },
  "window.new": () => void windowNew(),
  "tab.detach": (s) => { if (s.active !== null) void detachTab(s.active); },
  "group.openSaved": () => useStore.setState({ groupEdit: { mode: "saved", tab: -1 } }),
  "group.saveClose": (s) => { const g = activeGroup(s); if (g !== undefined) void saveCloseGroup(g); },
  "group.new": (s) => { if (s.active !== null) s.groupTab(s.active); },
  "group.collapse": (s) => { const g = activeGroup(s); if (g !== undefined) s.toggle(g); },
  "group.rename": (s) => { if (activeGroup(s) !== undefined && s.active !== null) useStore.setState({ groupEdit: { mode: "rename", tab: s.active } }); },
  "group.setColor": (s) => { if (activeGroup(s) !== undefined && s.active !== null) useStore.setState({ groupEdit: { mode: "color", tab: s.active } }); },
  "tab.moveToGroup": (s) => { if (s.active !== null) useStore.setState({ groupEdit: { mode: "move", tab: s.active } }); },
  zoomIn: (s) => s.setZoom(zoomIn(s.zoom)),
  theme: (s) => s.cycleTheme(),
  "view.invertPages": (s) => {
    writeStorage("invertPages", s.invertPages ? "0" : "1");
    useStore.setState({ invertPages: !s.invertPages });
  },
  find: () => useStore.setState({ findOpen: true }),
  findNext: () => stepHit(1),
  findPrev: () => stepHit(-1),
  outline: (s) => useStore.setState({ sidebar: true, panel: s.panel === "outline" && s.sidebar ? "thumbs" : "outline" }),
  "annot.exportMarkdown": (s) => { if (s.active !== null) void exportAnnotationsMarkdown(s.active).catch(() => undefined); },
  annotations: (s) => useStore.setState({ sidebar: true, panel: s.panel === "annotations" && s.sidebar ? "thumbs" : "annotations" }),
  sidebar: (s) => useStore.setState({ sidebar: !s.sidebar }),
  viewMode: (s) => s.setMode(nextMode(s.mode)),
  ...Object.fromEntries(viewModes.map((m) => [`view.${m}`, (s: Store) => s.setMode(m)])),
  back: (s) => {
    const r = goBack(s.history, s.current);
    if (r) { s.goPage(r.page); useStore.setState({ history: r.h }); }
  },
  forward: (s) => {
    const r = goForward(s.history, s.current);
    if (r) { s.goPage(r.page); useStore.setState({ history: r.h }); }
  },
  prevPage: (s) => s.goPage(s.current - 1),
  nextPage: (s) => s.goPage(s.current + 1),
  zoomOut: (s) => s.setZoom(zoomOut(s.zoom)),
  "tab.next": (s) => goTab(s, 1),
  "tab.prev": (s) => goTab(s, -1),
  firstPage: (s) => s.goPage(0),
  lastPage: (s) => s.goPage((s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0)) - 1),
  fitWidth: () => fit(false),
  fitPage: () => fit(true),
  presentation: (s) => void (s.presentation ? leavePresentation() : enterPresentation()),
  settings: () => useStore.setState({ settingsOpen: true }),
  "settings.reset": () => commitSettings(() => defaultSettings()),
  "synctex.setEditor": () => useStore.setState({ settingsOpen: true, settingsFocus: "synctex" }),
  "synctex.inverseAtCursor": (s) => {
    const c = getCursor();
    if (c && c.doc === s.active) inverseSearch(c.doc, c.page, c.x, c.y);
  },
};

export function run(id: string) {
  actions[id]?.(useStore.getState());
}
