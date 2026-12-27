import { translate, type Key } from "../model/i18n";
import { DEFAULT_LANGS } from "../model/ocrComponents";
import { printPages, printSequence, type PrintOptions } from "../model/print";
import { firstFrom, wrapIndex, type Hit } from "../model/search";
import { fitPage, fitWidth } from "../model/zoom";
import { isFullscreen, keepDisplayAwake, setFullscreen } from "../platform/display";
import {
  componentsCancel,
  componentsInstall,
  componentsRemove,
  componentsStatus,
  docOcr,
  docOpen,
  docPdfaCheck,
  docPdfaConvert,
  docReloadDisk,
  docSearch,
  docSetMetadata,
  docUnlock,
  ocrCancel,
  ocrLanguages,
  openUri,
  setWindowTitle,
  synctexInverse,
} from "../platform/ipc";
import { errorCode, toAppError, withoutKey } from "./helpers";
import { useStore } from "./state";

export const openDialog = () => void docOpen();

export function openLink(uri: string) {
  const t = (k: Key) => translate(useStore.getState().locale, k);
  return openUri(uri, t("link.confirm"), [t("link.open"), t("link.always"), t("unsaved.cancel")]);
}

export const setTitle = (title: string) => void setWindowTitle(title).catch(() => undefined);

export const saveMeta = (values: string[]) => {
  const { active } = useStore.getState();
  useStore.setState({ meta: null, props: null });
  if (active !== null) void docSetMetadata(active, values.slice(0, 4)).catch(() => undefined);
};

export const reloadFromDisk = (doc: number) =>
  docReloadDisk(doc).then(
    () => useStore.setState((st) => ({ conflict: withoutKey(st.conflict, doc), redactMarks: withoutKey(st.redactMarks, doc) })),
    () => undefined,
  );

let cursor: { doc: number; page: number; x: number; y: number } | null = null;
export function setCursor(doc: number, page: number, x: number, y: number) {
  cursor = { doc, page, x, y };
}
export const getCursor = () => cursor;

export function inverseSearch(doc: number, page: number, x: number, y: number) {
  void synctexInverse(doc, page, x, y).catch((e: unknown) => useStore.setState({ synctexNotice: toAppError(e) }));
}

export const cancelOcr = () => void ocrCancel();

export const openOcrAsk = (doc: number) =>
  void ocrLanguages()
    .then((available) =>
      useStore.setState({
        ocrAsk: { doc, available, langs: available.filter((l) => (DEFAULT_LANGS as readonly string[]).includes(l)), force: false },
      }),
    )
    .catch(() => undefined);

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
  if (ids.length === 0 || useStore.getState().componentsJob !== null) return;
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

export function startPrint(doc: number, opts: PrintOptions, picked: number[], current: number) {
  const count = useStore.getState().docs[doc]?.pages.length ?? 0;
  const pages = printSequence(printPages(opts, count, picked, current), opts.copies, opts.collate);
  if (pages.length === 0) return;
  useStore.setState({ printAsk: null, printJob: { doc, pages, opts } });
}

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

export async function checkPdfa(convert: boolean, unicode: boolean) {
  const { active } = useStore.getState();
  if (active === null) return;
  const report = await docPdfaCheck(active, unicode).catch((e: unknown) => ({ blockers: [], ghostscript: false, error: errorCode(e) }));
  useStore.setState({ pdfa: { removed: null, error: null, unicode, ...report } });
  if (convert && !report.blockers.some((b) => !b.removable)) await convertPdfa(false);
}

export const setPdfaLevel = (unicode: boolean) => void checkPdfa(false, unicode);

export function fit(whole: boolean) {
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
