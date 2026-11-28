import { create } from "zustand";
import { DocInfo } from "../model/doc";
import { docClose, docOpen, fetchTile, onDoc } from "../platform/ipc";
import { addTab, closeTab, emptyTabs, updateTab, type TabsState } from "../model/tabs";

type Store = TabsState & {
  docs: Record<number, DocInfo>;
  locale: string;
  upsert: (info: DocInfo, isNew: boolean) => void;
  close: (id: number) => void;
  activate: (id: number) => void;
};

export const useStore = create<Store>((set) => ({
  ...emptyTabs,
  docs: {},
  locale: navigator.language,
  upsert: (info, isNew) =>
    set((s) => ({
      ...(isNew ? addTab(s, { id: info.id, title: info.title }) : updateTab(s, info.id, info.title)),
      docs: { ...s.docs, [info.id]: info },
    })),
  close: (id) =>
    set((s) => {
      const { [id]: _gone, ...docs } = s.docs;
      return { ...closeTab(s, id), docs };
    }),
  activate: (id) => set({ active: id }),
}));

export const openDialog = () => void docOpen();
export const loadTile = fetchTile;

export function closeDoc(id: number) {
  void docClose(id);
  useStore.getState().close(id);
}

export function subscribeDocs(): () => void {
  const { upsert } = useStore.getState();
  const subs = [onDoc("doc:opened", (d) => upsert(d, true)), onDoc("doc:reloaded", (d) => upsert(d, false))];
  return () => subs.forEach((p) => p.then((off) => off()));
}
