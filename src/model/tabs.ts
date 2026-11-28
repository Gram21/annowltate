export type Tab = { id: number; title: string; groupId?: string; pinned?: boolean };
export type TabGroup = { id: string; name: string; color: string; collapsed: boolean };
export type TabsState = { tabs: Tab[]; groups: TabGroup[]; active: number | null };

export const emptyTabs: TabsState = { tabs: [], groups: [], active: null };

export function addTab(s: TabsState, tab: Tab): TabsState {
  return { ...s, tabs: [...s.tabs, tab], active: tab.id };
}

export function closeTab(s: TabsState, id: number): TabsState {
  const i = s.tabs.findIndex((t) => t.id === id);
  if (i < 0) return s;
  const tabs = s.tabs.filter((t) => t.id !== id);
  const active = s.active === id ? (tabs[Math.min(i, tabs.length - 1)]?.id ?? null) : s.active;
  return { ...s, tabs, active };
}

export function updateTab(s: TabsState, id: number, title: string): TabsState {
  return { ...s, tabs: s.tabs.map((t) => (t.id === id ? { ...t, title } : t)) };
}
