import { translate, type Key } from "../model/i18n";
import { groupTabIds, placeTabs } from "../model/tabs";
import {
  appQuit,
  docClose,
  groupSave,
  groupSavedDelete,
  groupSavedOpen,
  sessionRestoreLast,
  tabDetach,
  tabMove,
  windowClose,
  type SessionRestored,
  type SessionSave,
} from "../platform/ipc";
import { saveDocView, viewOf } from "./helpers";
import { showCurrentLater, useStore } from "./state";
import type { Store } from "./types";

export async function detachTab(id: number): Promise<boolean> {
  await saveDocView(useStore.getState(), id);
  const ok = await tabDetach(id).then(() => true, () => false);
  if (ok) useStore.getState().close(id);
  return ok;
}

// REQ-TAB-140
export async function moveTabToMain(id: number): Promise<boolean> {
  await saveDocView(useStore.getState(), id);
  return tabMove(id).then(() => true, () => false);
}

export async function closeDetached(id: number) {
  if (await closeDoc(id)) await windowClose();
}

// REQ-PLT-120
export async function closeDoc(id: number): Promise<boolean> {
  const s = useStore.getState();
  const t = (k: Key) => translate(s.locale, k);
  await saveDocView(s, id);
  const ok = await docClose(id, t("unsaved.message"), [t("unsaved.save"), t("unsaved.discard"), t("unsaved.cancel")]).catch(() => false);
  if (ok) useStore.getState().close(id);
  return ok;
}

export async function closeGroup(groupId: string) {
  for (const id of groupTabIds(useStore.getState(), groupId)) if (!(await closeDoc(id))) return;
}

async function closeDirtyTabsThen(finish: () => Promise<void>) {
  for (const tab of [...useStore.getState().tabs]) {
    if (!useStore.getState().dirty[tab.id]) continue;
    useStore.getState().activate(tab.id);
    if (!(await closeDoc(tab.id))) return;
  }
  await finish();
}

export const closeSecondary = () => closeDirtyTabsThen(windowClose);
export const closeAll = () => closeDirtyTabsThen(appQuit);

export function applySession(r: SessionRestored) {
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

export function sessionLayout(s: Store): SessionSave {
  return {
    tabs: s.tabs.map((t) => {
      const view = viewOf(s, t.id);
      return { doc: t.id, group: t.groupId ?? null, pinned: t.pinned ?? false, page: view?.page ?? 0, zoom: view?.zoom ?? s.zoom, name: t.name };
    }),
    groups: s.groups,
    active: s.active,
  };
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
