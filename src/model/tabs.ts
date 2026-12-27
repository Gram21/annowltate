export type Tab = { id: number; title: string; name?: string; groupId?: string; pinned?: boolean };
export type TabGroup = { id: string; name: string; color: string; collapsed: boolean };
export type ClosedTab = { tab: Tab; index: number; group?: TabGroup };
export type TabsState = { tabs: Tab[]; groups: TabGroup[]; active: number | null; closed: ClosedTab[] };

export const emptyTabs: TabsState = { tabs: [], groups: [], active: null, closed: [] };

const pinnedFirst = (tabs: Tab[]) => [...tabs.filter((t) => t.pinned), ...tabs.filter((t) => !t.pinned)];
const patch = (s: TabsState, id: number, p: Partial<Tab>): TabsState => ({ ...s, tabs: s.tabs.map((t) => (t.id === id ? { ...t, ...p } : t)) });

export function detachedDoc(label: string): number | null {
  const m = /^doc-(\d+)$/.exec(label);
  return m ? Number(m[1]) : null;
}

export function addTab(s: TabsState, tab: Tab): TabsState {
  return { ...s, tabs: [...s.tabs, tab], active: tab.id };
}

export function closeTab(s: TabsState, id: number): TabsState {
  const i = s.tabs.findIndex((t) => t.id === id);
  if (i < 0) return s;
  const tabs = s.tabs.filter((t) => t.id !== id);
  const active = s.active === id ? (tabs[Math.min(i, tabs.length - 1)]?.id ?? null) : s.active;
  const closing = s.tabs[i]!;
  const group = s.groups.find((g) => g.id === closing.groupId);
  const groups = s.groups.filter((g) => tabs.some((t) => t.groupId === g.id));
  return { ...s, tabs, groups, active, closed: [...s.closed, { tab: closing, index: i, group }] };
}

export function reopenTab(s: TabsState, id: number): TabsState {
  const last = s.closed[s.closed.length - 1];
  if (!last) return s;
  const groups = last.group && !s.groups.some((g) => g.id === last.group!.id) ? [...s.groups, last.group] : s.groups;
  const tabs = s.tabs.filter((t) => t.id !== id);
  tabs.splice(Math.min(last.index, tabs.length), 0, { ...last.tab, ...s.tabs.find((t) => t.id === id), id });
  return { ...s, groups, tabs: pinnedFirst(tabs), active: id, closed: s.closed.slice(0, -1) };
}

export const tabLabel = (t: Tab) => t.name ?? t.title;

export const windowTitle = (name: string | undefined, dirty: boolean) => (name === undefined ? "annowltate" : `${dirty ? "● " : ""}${name} - annowltate`);

export function updateTab(s: TabsState, id: number, title: string): TabsState {
  return patch(s, id, { title });
}

// REQ-TAB-75
export function renameTab(s: TabsState, id: number, name: string): TabsState {
  const trimmed = name.trim();
  return patch(s, id, { name: trimmed === "" ? undefined : trimmed });
}

export function moveTab(s: TabsState, id: number, to: number): TabsState {
  const from = s.tabs.findIndex((t) => t.id === id);
  if (from < 0) return s;
  const tabs = [...s.tabs];
  const [tab] = tabs.splice(from, 1);
  tabs.splice(Math.max(0, Math.min(to, tabs.length)), 0, tab!);
  return { ...s, tabs: pinnedFirst(tabs) };
}

// REQ-TAB-112
export function dropTab(s: TabsState, id: number, targetId: number, after: boolean, outside = false): TabsState {
  const target = s.tabs.find((t) => t.id === targetId);
  const moved = s.tabs.find((t) => t.id === id);
  if (!target || !moved || id === targetId) return s;
  const rest = s.tabs.filter((t) => t.id !== id);
  const at = rest.findIndex((t) => t.id === targetId) + (after ? 1 : 0);
  const members = rest.filter((t) => t.groupId !== undefined && t.groupId === target.groupId);
  const atEdge = after ? target.id === members.at(-1)?.id : target.id === members[0]?.id;
  const groupId = outside && atEdge ? undefined : target.groupId;
  const tabs = [...rest.slice(0, at), { ...moved, groupId }, ...rest.slice(at)];
  return { ...s, tabs: pinnedFirst(tabs), groups: s.groups.filter((g) => tabs.some((t) => t.groupId === g.id)) };
}

export type TabSlotRect = { id: number; left: number; width: number; groupId?: string };
export type DropTarget = { id: number; edge: "before" | "after"; joinGroup: boolean };

export function dropTargetAt(
  clientX: number,
  draggedId: number,
  slots: readonly TabSlotRect[],
  outside = false,
): DropTarget | null {
  const hit = slots.find((s) => clientX >= s.left && clientX <= s.left + s.width);
  if (!hit || hit.id === draggedId) return null;
  const after = clientX > hit.left + hit.width / 2;
  const rim = after ? clientX > hit.left + hit.width * 0.75 : clientX < hit.left + hit.width * 0.25;
  return {
    id: hit.id,
    edge: after ? "after" : "before",
    joinGroup: hit.groupId !== undefined && !(outside || rim),
  };
}

export function pinTab(s: TabsState, id: number, pinned: boolean): TabsState {
  const next = patch(s, id, { pinned });
  return { ...next, tabs: pinnedFirst(next.tabs) };
}

export function newGroup(s: TabsState, ids: number[], group: Omit<TabGroup, "collapsed">): TabsState {
  const groups = [...s.groups, { ...group, collapsed: false }];
  return { ...s, groups, tabs: s.tabs.map((t) => (ids.includes(t.id) ? { ...t, groupId: group.id } : t)) };
}

export function moveToGroup(s: TabsState, id: number, groupId: string | undefined): TabsState {
  if (groupId !== undefined && !s.groups.some((g) => g.id === groupId)) return s;
  const last = groupId === undefined ? undefined : s.tabs.filter((t) => t.groupId === groupId && t.id !== id).at(-1);
  const placed = last && s.tabs.find((t) => t.id === id)?.groupId !== groupId ? dropTab(s, id, last.id, true) : s;
  const moved = patch(placed, id, { groupId });
  return { ...moved, groups: moved.groups.filter((g) => moved.tabs.some((t) => t.groupId === g.id)) };
}

export function editGroup(s: TabsState, groupId: string, p: Partial<Pick<TabGroup, "name" | "color">>): TabsState {
  return { ...s, groups: s.groups.map((g) => (g.id === groupId ? { ...g, ...p } : g)) };
}

export function toggleGroup(s: TabsState, groupId: string): TabsState {
  const g = s.groups.find((x) => x.id === groupId);
  if (!g) return s;
  return { ...s, groups: s.groups.map((x) => (x.id === groupId ? { ...x, collapsed: !g.collapsed } : x)) };
}

export type Placement = { id: number; groupId?: string; pinned: boolean; title?: string; name?: string };

export function placeTabs(s: TabsState, placed: Placement[], groups: TabGroup[]): TabsState {
  const at = new Map(placed.map((p) => [p.id, p]));
  const known = new Set(s.tabs.map((t) => t.id));
  const added = placed.filter((p) => !known.has(p.id) && p.title !== undefined).map((p) => ({ id: p.id, title: p.title! }));
  const order = new Map(placed.map((p, i) => [p.id, i]));
  const sorted = [...s.tabs, ...added].sort((a, b) => (order.get(a.id) ?? -1) - (order.get(b.id) ?? -1));
  const tabs = pinnedFirst(sorted.map((t) => (at.has(t.id) ? { ...t, groupId: at.get(t.id)!.groupId, pinned: at.get(t.id)!.pinned, name: at.get(t.id)!.name } : t)));
  const all = [...s.groups, ...groups.filter((g) => !s.groups.some((x) => x.id === g.id))];
  return { ...s, tabs, groups: all.filter((g) => tabs.some((t) => t.groupId === g.id)) };
}

export function groupTabIds(s: TabsState, groupId: string): number[] {
  return s.tabs.filter((t) => t.groupId === groupId).map((t) => t.id);
}

export function adjacentTab(s: TabsState, d: 1 | -1): number | undefined {
  const n = s.tabs.length;
  const i = s.tabs.findIndex((t) => t.id === s.active);
  return n ? s.tabs[(i + d + n) % n]!.id : undefined;
}

export type SortKey = "name" | "opened" | "pages";

// REQ-TAB-115
export function sortTabs(s: TabsState, key: SortKey, desc: boolean, pages: (id: number) => number): TabsState {
  const cmp = (a: Tab, b: Tab) => {
    const r = key === "name" ? tabLabel(a).localeCompare(tabLabel(b), undefined, { numeric: true, sensitivity: "base" }) : key === "pages" ? pages(a.id) - pages(b.id) : a.id - b.id;
    return desc ? -r : r;
  };
  const units = new Map<string, Tab[]>();
  for (const t of s.tabs.filter((x) => !x.pinned)) units.set(t.groupId ?? `#${t.id}`, [...(units.get(t.groupId ?? `#${t.id}`) ?? []), t]);
  const sorted = [...units.values()].map((u) => u.sort(cmp)).sort((a, b) => cmp(a[0]!, b[0]!));
  return { ...s, tabs: [...s.tabs.filter((x) => x.pinned), ...sorted.flat()] };
}
