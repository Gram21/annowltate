import { describe, expect, test } from "vitest";
import { windowTitle, addTab, adjacentTab, closeTab, detachedDoc, dropTab, dropTargetAt, editGroup, emptyTabs, groupTabIds, moveTab, moveToGroup, newGroup, pinTab, placeTabs, renameTab, reopenTab, sortTabs, tabLabel, toggleGroup, type TabsState } from "./tabs";

const three = (): TabsState => [1, 2, 3].reduce((s, id) => addTab(s, { id, title: `t${id}` }), emptyTabs);
const ids = (s: TabsState) => s.tabs.map((t) => t.id);

test("REQ-PLT-110 window title carries the dirty marker and the file name", () => {
  expect(windowTitle("a.pdf", true)).toBe("● a.pdf - annowltate");
  expect(windowTitle("a.pdf", false)).toBe("a.pdf - annowltate");
  expect(windowTitle(undefined, false)).toBe("annowltate");
});

test("REQ-TAB-10 opened tab becomes active", () => {
  expect(ids(three())).toEqual([1, 2, 3]);
  expect(three().active).toBe(3);
});

test("REQ-TAB-40 closing active tab activates neighbour, last close clears", () => {
  let s = addTab(addTab(emptyTabs, { id: 1, title: "a" }), { id: 2, title: "b" });
  expect(s.active).toBe(2);
  s = closeTab(s, 2);
  expect(s.active).toBe(1);
  s = closeTab(s, 1);
  expect(s.active).toBeNull();
});

test("REQ-TAB-50 move tab", () => {
  expect(ids(moveTab(three(), 3, 0))).toEqual([3, 1, 2]);
});

test("REQ-TAB-60 pinned tabs stay left", () => {
  const s = pinTab(three(), 3, true);
  expect(ids(s)).toEqual([3, 1, 2]);
  expect(ids(moveTab(s, 1, 0))[0]).toBe(3);
});

test("REQ-TAB-20 next and previous tab wrap around", () => {
  const s = { ...three(), active: 3 };
  expect(adjacentTab(s, 1)).toBe(1);
  expect(adjacentTab(s, -1)).toBe(2);
  expect(adjacentTab({ ...s, active: 1 }, -1)).toBe(3);
  expect(adjacentTab(emptyTabs, 1)).toBeUndefined();
});

test("REQ-TAB-70 reopen closed tab at old position and make it active", () => {
  const s = reopenTab(closeTab(three(), 2), 7);
  expect(ids(s)).toEqual([1, 7, 3]);
  expect(s.active).toBe(7);
  expect(s.closed).toEqual([]);
});

test("REQ-TAB-70 reopen restores the group that closed with the tab", () => {
  const grouped = newGroup(three(), [2, 3], { id: "g", name: "Papers", color: "blue" });
  let s = closeTab(closeTab(grouped, 3), 2);
  expect(s.groups).toEqual([]);
  s = reopenTab(s, 7);
  expect(s.groups).toEqual([{ id: "g", name: "Papers", color: "blue", collapsed: false }]);
  expect(groupTabIds(s, "g")).toEqual([7]);
  expect(ids(reopenTab(s, 8))).toEqual([1, 7, 8]);
  expect(groupTabIds(reopenTab(s, 8), "g")).toEqual([7, 8]);
});

test("REQ-TAB-160 restored tabs get group and pinned state, pinned first, empty groups dropped", () => {
  const groups = [{ id: "g", name: "Papers", color: "blue", collapsed: false }, { id: "h", name: "Unused", color: "red", collapsed: false }];
  const s = placeTabs(three(), [{ id: 2, groupId: "g", pinned: false }, { id: 3, pinned: true }], groups);
  expect(ids(s)).toEqual([3, 1, 2]);
  expect(s.tabs[0]).toMatchObject({ id: 3, pinned: true });
  expect(groupTabIds(s, "g")).toEqual([2]);
  expect(s.groups).toEqual([groups[0]]);
});

describe("groups", () => {
  const grouped = () => newGroup(three(), [1, 2], { id: "g", name: "Papers", color: "blue" });

  test("REQ-TAB-80 create and REQ-TAB-90 edit", () => {
    const s = editGroup(grouped(), "g", { name: "X", color: "red" });
    expect(groupTabIds(s, "g")).toEqual([1, 2]);
    expect(s.groups[0]).toMatchObject({ name: "X", color: "red" });
  });

  test("REQ-TAB-100 collapse also works while the active tab is in the group, and expands again", () => {
    const s = { ...grouped(), active: 1 };
    const c = toggleGroup(s, "g");
    expect(c.groups[0]!.collapsed).toBe(true);
    expect(toggleGroup(c, "g").groups[0]!.collapsed).toBe(false);
  });

  test("REQ-TAB-110 move between groups, empty group disappears", () => {
    let s = moveToGroup(grouped(), 3, "g");
    expect(groupTabIds(s, "g")).toEqual([1, 2, 3]);
    s = moveToGroup(moveToGroup(moveToGroup(s, 1, undefined), 2, undefined), 3, undefined);
    expect(s.groups).toEqual([]);
    expect(moveToGroup(s, 1, "nope")).toBe(s);
  });
});

test("REQ-TAB-164 placed groups keep the groups of the tabs already open", () => {
  const open = newGroup(three(), [1], { id: "a", name: "A", color: "red" });
  const s = placeTabs(open, [{ id: 9, groupId: "b", pinned: false, title: "x.pdf" }], [{ id: "b", name: "B", color: "blue", collapsed: false }]);
  expect(s.groups.map((g) => g.id)).toEqual(["a", "b"]);
  expect(groupTabIds(s, "a")).toEqual([1]);
  expect(groupTabIds(s, "b")).toEqual([9]);
});

test("REQ-TAB-170 placeTabs adds titled tabs in session order", () => {
  const s = placeTabs(three(), [{ id: 3, pinned: false }, { id: 9, pinned: false, title: "gone.pdf" }, { id: 2, pinned: false }], []);
  expect(ids(s)).toEqual([1, 3, 9, 2]);
  expect(s.tabs.find((t) => t.id === 9)?.title).toBe("gone.pdf");
});

test("REQ-TAB-130 a detached window label names its document", () => {
  expect(detachedDoc("doc-7")).toBe(7);
  expect(detachedDoc("main")).toBeNull();
  expect(detachedDoc("doc-x")).toBeNull();
});

describe("REQ-TAB-112 drop a tab next to a grouped tab", () => {
  const grouped = () => newGroup(newGroup([1, 2, 3, 4].reduce((s, id) => addTab(s, { id, title: `t${id}` }), emptyTabs), [2, 3], { id: "g", name: "G", color: "#f00" }), [], { id: "h", name: "H", color: "#0f0" });
  const gid = (s: TabsState, id: number) => s.tabs.find((t) => t.id === id)?.groupId;

  test("dropping next to a grouped tab joins the group", () => {
    const s = dropTab(grouped(), 4, 2, false);
    expect(ids(s)).toEqual([1, 4, 2, 3]);
    expect(gid(s, 4)).toBe("g");
    expect(ids(dropTab(grouped(), 1, 3, true))).toEqual([2, 3, 1, 4]);
    expect(gid(dropTab(grouped(), 1, 3, true), 1)).toBe("g");
  });

  test("outside at the group edge leaves the group and stays adjacent", () => {
    const s = dropTab(grouped(), 4, 3, true, true);
    expect(ids(s)).toEqual([1, 2, 3, 4]);
    expect(gid(s, 4)).toBeUndefined();
    const b = dropTab(grouped(), 1, 2, false, true);
    expect(ids(b)).toEqual([1, 2, 3, 4]);
    expect(gid(b, 1)).toBeUndefined();
  });

  test("outside in the middle of a group still joins it", () => {
    expect(gid(dropTab(grouped(), 4, 2, true, true), 4)).toBe("g");
  });

  test("moving the last member out removes the emptied group", () => {
    const s = dropTab(grouped(), 2, 1, true);
    expect(gid(s, 2)).toBeUndefined();
    expect(dropTab(s, 3, 1, true).groups).toEqual([]);
  });

  test("dropping ungrouped next to ungrouped tab leaves the group", () => {
    expect(gid(dropTab(grouped(), 2, 4, false), 2)).toBeUndefined();
  });
});

test("REQ-TAB-110 moving a tab to a group keeps the group contiguous", () => {
  const s = newGroup([1, 2, 3, 4].reduce((acc, id) => addTab(acc, { id, title: `t${id}` }), emptyTabs), [1, 2], { id: "g", name: "G", color: "#f00" });
  expect(moveToGroup(s, 4, "g").tabs.map((t) => t.id)).toEqual([1, 2, 4, 3]);
});

test("REQ-TAB-75 renames a tab for display and resets it on an empty name", () => {
  const s = addTab(emptyTabs, { id: 1, title: "a.pdf" });
  const named = renameTab(s, 1, "  Intro ");
  expect(named.tabs[0]).toMatchObject({ title: "a.pdf", name: "Intro" });
  expect(tabLabel(named.tabs[0]!)).toBe("Intro");
  expect(renameTab(named, 1, "   ").tabs[0]!.name).toBeUndefined();
  expect(tabLabel(renameTab(named, 1, "").tabs[0]!)).toBe("a.pdf");
});

test("REQ-TAB-75 placing a restored tab keeps its saved name", () => {
  const s = placeTabs(emptyTabs, [{ id: 1, pinned: false, title: "a.pdf", name: "Intro" }], []);
  expect(s.tabs[0]).toMatchObject({ title: "a.pdf", name: "Intro" });
});

describe("sortTabs", () => {
  const base: TabsState = {
    tabs: [
      { id: 1, title: "b.pdf" },
      { id: 2, title: "a.pdf", groupId: "g" },
      { id: 3, title: "c.pdf", groupId: "g" },
      { id: 4, title: "A2.pdf", pinned: true },
      { id: 5, title: "0.pdf" },
    ],
    groups: [{ id: "g", name: "G", color: "#000", collapsed: false }],
    active: 1,
    closed: [],
  };
  const ids = (s: TabsState) => s.tabs.map((t) => t.id);
  test("sorts by the shown name of a renamed tab (REQ-TAB-75)", () => {
    const s = renameTab(addTab(addTab(emptyTabs, { id: 1, title: "b.pdf" }), { id: 2, title: "c.pdf" }), 1, "z");
    expect(ids(sortTabs(s, "name", false, () => 0))).toEqual([2, 1]);
  });

  test("sorts by name keeping pinned first and groups contiguous (REQ-TAB-115)", () => {
    expect(ids(sortTabs(base, "name", false, () => 0))).toEqual([4, 5, 2, 3, 1]);
    expect(ids(sortTabs(base, "name", true, () => 0))).toEqual([4, 3, 2, 1, 5]);
  });
  test("sorts by opening order and page count", () => {
    expect(ids(sortTabs(base, "opened", true, () => 0))).toEqual([4, 5, 3, 2, 1]);
    expect(ids(sortTabs(base, "pages", false, (id) => 10 - id))).toEqual([4, 5, 3, 2, 1]);
  });
});

test("dropTargetAt maps pointer position to edge and group-join state", () => {
  const slots = [
    { id: 1, left: 0, width: 100 },
    { id: 2, left: 100, width: 100, groupId: "g" },
  ];
  expect(dropTargetAt(50, 1, slots)).toBeNull();
  expect(dropTargetAt(250, 1, slots)).toBeNull();
  expect(dropTargetAt(110, 1, slots)).toEqual({ id: 2, edge: "before", joinGroup: false });
  expect(dropTargetAt(140, 1, slots)).toEqual({ id: 2, edge: "before", joinGroup: true });
  expect(dropTargetAt(160, 1, slots)).toEqual({ id: 2, edge: "after", joinGroup: true });
  expect(dropTargetAt(190, 1, slots)).toEqual({ id: 2, edge: "after", joinGroup: false });
  expect(dropTargetAt(160, 1, slots, true)).toEqual({ id: 2, edge: "after", joinGroup: false });
});
