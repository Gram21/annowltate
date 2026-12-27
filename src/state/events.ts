import { commands, needsDoc } from "../model/commands";
import type { DocInfo } from "../model/doc";
import { activeProfile } from "../model/profiles";
import { detachedDoc } from "../model/tabs";
import {
  appReady,
  docSigned,
  docView,
  menuSet,
  onCloseRequested,
  onComponentProgress,
  onConflict,
  onDirty,
  onDoc,
  onFocusDoc,
  onMenuCommand,
  onOcrProgress,
  onOpenFailed,
  onPasswordRequired,
  onReloadFailed,
  onSynctexError,
  onSynctexTarget,
  onTabIncoming,
  sessionAskPending,
  sessionSave,
  sigList,
  tabAdopt,
  windowFocus,
  windowLabel,
} from "../platform/ipc";
import { run } from "./commands";
import { RESTORE_VIEW_DELAY_MS, SESSION_SAVE_DEBOUNCE_MS, SYNCTEX_HIGHLIGHT_MS, withoutKey } from "./helpers";
import { showCurrentLater, useStore } from "./state";
import { applySession, closeAll, closeDetached, closeSecondary, sessionLayout } from "./tabs";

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

export function subscribeSession(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const unsave = useStore.subscribe((n, p) => {
    if (n.tabs === p.tabs && n.groups === p.groups && n.active === p.active && n.current === p.current && n.zoom === p.zoom && n.views === p.views) return;
    clearTimeout(timer);
    timer = setTimeout(() => void sessionSave(sessionLayout(useStore.getState())), SESSION_SAVE_DEBOUNCE_MS);
  });
  return () => {
    unsave();
    clearTimeout(timer);
  };
}

export function subscribeDocs(): () => void {
  const { upsert } = useStore.getState();
  const label = windowLabel();
  const detached = detachedDoc(label);
  const secondary = label.startsWith("win-");
  let stopped = false;
  let closing = false;
  let synctexTimer: ReturnType<typeof setTimeout> | undefined;
  let unsession = () => {};

  const restore = async (id: number) => {
    const v = await docView(id).catch(() => null);
    if (!v || useStore.getState().active !== id) return;
    useStore.getState().setZoom(v[1]);
    setTimeout(() => {
      if (useStore.getState().active === id) useStore.getState().goPage(v[0]);
    }, RESTORE_VIEW_DELAY_MS);
  };

  const opened = (d: DocInfo) => {
    upsert(d, true);
    void restore(d.id);
    void docSigned(d.id).then((on) => on && useStore.setState((st) => ({ signed: { ...st.signed, [d.id]: true } }))).catch(() => undefined);
  };

  const flag = (key: "dirty" | "conflict", doc: number, on: boolean) =>
    useStore.setState((st) => ({ [key]: on ? { ...st[key], [doc]: true } : withoutKey(st[key], doc) }));

  const requestClose = () => {
    if (closing) return;
    closing = true;
    void (detached !== null ? closeDetached(detached) : secondary ? closeSecondary() : closeAll()).finally(() => {
      closing = false;
    });
  };

  const subs = [onDoc("doc:opened", opened), onDoc("doc:reloaded", (d) => upsert(d, false))];
  subs.push(onDirty((d) => { flag("dirty", d.doc, d.dirty); if (!d.dirty) flag("conflict", d.doc, false); }));
  subs.push(onConflict((doc) => flag("conflict", doc, true)));
  subs.push(onFocusDoc((doc) => {
    if (!useStore.getState().tabs.some((t) => t.id === doc)) return;
    useStore.getState().activate(doc);
    void windowFocus().catch(() => undefined);
  }));
  subs.push(onTabIncoming((doc) => void tabAdopt(doc).then(opened, () => undefined)));
  subs.push(onCloseRequested(requestClose));
  subs.push(onReloadFailed((d) => useStore.getState().markStale(d.doc)));
  subs.push(onSynctexTarget((t) => {
    useStore.getState().activate(t.doc);
    useStore.getState().goPage(t.page);
    showCurrentLater();
    useStore.setState({ synctex: t, synctexNotice: null });
    clearTimeout(synctexTimer);
    synctexTimer = setTimeout(() => useStore.setState((st) => (st.synctex === t ? { synctex: null } : {})), SYNCTEX_HIGHLIGHT_MS);
  }));
  subs.push(onSynctexError((e) => useStore.setState({ synctexNotice: e })));
  subs.push(onPasswordRequired((d) => useStore.setState({ unlock: { doc: d.doc, name: d.name, wrong: false } })));
  subs.push(onOpenFailed((e) => useStore.setState({ openError: e })));
  subs.push(onOcrProgress((p) => useStore.setState({ ocr: { done: p.done, total: p.total } })));
  subs.push(onComponentProgress((p) => useStore.setState((s) => ({ componentsJob: s.componentsJob && { ...s.componentsJob, id: p.id, done: p.done, total: p.total } }))));

  useStore.setState({ detachedWindow: detached !== null });
  void sigList().then((signatures) => {
    if (!stopped) useStore.setState({ signatures });
  });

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
    clearTimeout(synctexTimer);
    unsession();
    subs.forEach((p) => p.then((off) => off()));
  };
}
