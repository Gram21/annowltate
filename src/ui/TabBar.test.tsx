// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { TabBar } from "./TabBar";

const ipc = vi.hoisted(() => ({ tabDetach: vi.fn(() => Promise.resolve()), tabMove: vi.fn(() => Promise.resolve()), docSetView: vi.fn(() => Promise.resolve()), groupSave: vi.fn(() => Promise.resolve()), groupSavedDelete: vi.fn(() => Promise.resolve()), docClose: vi.fn(() => Promise.resolve(true)) }));
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

const t =(key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

const tabSelect = (title: string) => screen.getByRole("button", { name: title });
const menu = () => screen.queryByRole("menu", { name: t("tab.menu") });
const items = () => screen.getAllByRole("menuitem");

beforeEach(() => {
  useStore.setState(initial, true);
  act(() => {
    useStore.setState({
      tabs: [{ id: 1, title: "a.pdf" }, { id: 2, title: "b.pdf" }],
      groups: [],
      active: 1,
    });
  });
  render(<TabBar />);
});

describe("TabBar keyboard menu", () => {
  it("REQ-NFR-210 opens the tab menu with Shift+F10 and focuses the first item", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F10", shiftKey: true });

    expect(menu()).not.toBeNull();
    expect(items().map((i) => i.textContent)).toEqual([t("tab.pin"), t("tab.rename"), t("tab.group")]);
    expect(document.activeElement).toBe(items()[0]);
  });

  it("REQ-NFR-210 opens the tab menu with the ContextMenu key", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "ContextMenu" });

    expect(menu()).not.toBeNull();
    expect(document.activeElement).toBe(items()[0]);
  });

  it("REQ-NFR-210 moves focus with arrow, Home, and End keys and wraps at both ends", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F10", shiftKey: true });
    const [first, second] = items();
    const last = items().at(-1)!;

    fireEvent.keyDown(first!, { key: "ArrowDown" });
    expect(document.activeElement).toBe(second);
    fireEvent.keyDown(second!, { key: "ArrowUp" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first!, { key: "ArrowUp" });
    expect(document.activeElement).toBe(last);
    fireEvent.keyDown(last, { key: "ArrowDown" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first!, { key: "End" });
    expect(document.activeElement).toBe(last);
    fireEvent.keyDown(last, { key: "Home" });
    expect(document.activeElement).toBe(first);
  });

  it.each(["Escape", "Tab"])("REQ-NFR-210 closes on %s and returns focus to the tab", (key) => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F10", shiftKey: true });

    fireEvent.keyDown(document.activeElement!, { key });
    expect(menu()).toBeNull();
    expect(document.activeElement).toBe(tabSelect("a.pdf"));
  });

  it("REQ-TAB-60 pins the tab from the menu and closes the menu", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F10", shiftKey: true });

    fireEvent.click(items()[0]!);
    expect(useStore.getState().tabs.find((x) => x.id === 1)?.pinned).toBe(true);
    expect(menu()).toBeNull();
    expect(document.activeElement?.classList.contains("tab-select")).toBe(true);
  });
});

describe("TabBar group rename", () => {
  it("REQ-TAB-90 opens the group dialog on double click and does not call window.prompt", () => {
    const prompt = vi.spyOn(window, "prompt");
    act(() => {
      useStore.setState({ groups: [{ id: "g", name: "Work", color: "#c00", collapsed: false }], tabs: [{ id: 1, title: "a.pdf", groupId: "g" }, { id: 2, title: "b.pdf" }] });
    });
    fireEvent.doubleClick(screen.getByText("Work"));

    expect(useStore.getState().groupEdit).toEqual({ mode: "rename", tab: 1 });
    expect(prompt).not.toHaveBeenCalled();
  });

  it("REQ-TAB-90 shows a renamed and recolored group on the label and on the group tabs", () => {
    act(() => {
      useStore.setState({ groups: [{ id: "g", name: "Work", color: "#c00000", collapsed: false }], tabs: [{ id: 1, title: "a.pdf", groupId: "g" }, { id: 2, title: "b.pdf" }] });
    });
    act(() => {
      useStore.getState().rename("g", "Study");
      useStore.getState().recolor("g", "#0000ff");
    });
    const label = screen.getByText("Study");
    expect(label.style.background).toBe("rgb(0, 0, 255)");
    expect(tabSelect("a.pdf").closest(".tab")!.getAttribute("style")).toContain("rgb(0, 0, 255)");
    expect(screen.queryByText("Work")).toBeNull();
  });

  it("REQ-TAB-150 shows the title, the dirty mark and the reload mark in the tab", () => {
    act(() => {
      useStore.setState({ dirty: { 1: true }, reloaded: { 2: true } });
    });
    expect(tabSelect("● a.pdf")).not.toBeNull();
    expect(tabSelect("⟳ b.pdf")).not.toBeNull();
  });

  it("REQ-TAB-120 offers to close the group from the menu of a grouped tab", () => {
    act(() => {
      useStore.setState({ groups: [{ id: "g", name: "Work", color: "#c00000", collapsed: false }], tabs: [{ id: 1, title: "a.pdf", groupId: "g" }, { id: 2, title: "b.pdf" }] });
    });
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F10", shiftKey: true });
    expect(items().map((i) => i.textContent)).toEqual([t("tab.pin"), t("tab.rename"), t("tab.ungroup"), t("tab.closeGroup")]);
  });
});

const fire = (type: string, x: number, y: number, altKey = false) => {
  const e = new Event(type, { bubbles: true });
  Object.defineProperties(e, { clientX: { value: x }, clientY: { value: y }, altKey: { value: altKey } });
  act(() => void window.dispatchEvent(e));
};
const rect = (left: number, top: number, w: number, h: number) => ({ left, top, width: w, height: h, right: left + w, bottom: top + h, x: left, y: top, toJSON: () => ({}) });
const drag = (title: string, over: Element | null, x: number, y: number, altKey = false) => {
  const el = screen.getByRole("button", { name: title }).closest(".tab")!;
  const down = new Event("pointerdown", { bubbles: true });
  Object.defineProperties(down, { clientX: { value: 0 }, clientY: { value: 0 }, button: { value: 0 } });
  fireEvent(el, down);
  document.elementFromPoint = () => over;
  fire("pointermove", x, y, altKey);
  fire("pointerup", x, y, altKey);
};

describe("TabBar detach by drag", () => {
  const tabElement = (title: string) => tabSelect(title).closest(".tab")!;

  it("REQ-TAB-130 dropping a tab outside the tab bar detaches it", async () => {
    ipc.tabDetach.mockClear();
    screen.getByRole("navigation").getBoundingClientRect = () => rect(0, 0, 300, 30);
    drag("b.pdf", null, 500, 500);
    await vi.waitFor(() => expect(ipc.tabDetach).toHaveBeenCalledWith(2));
    await vi.waitFor(() => expect(useStore.getState().tabs.map((x) => x.id)).toEqual([1]));
  });

  it("REQ-TAB-50 dropping on another tab reorders without detaching", () => {
    ipc.tabDetach.mockClear();
    const a = tabElement("a.pdf");
    a.getBoundingClientRect = () => rect(0, 0, 100, 10);
    drag("b.pdf", a, 20, 5);
    expect(ipc.tabDetach).not.toHaveBeenCalled();
    expect(useStore.getState().tabs.map((x) => x.id)).toEqual([2, 1]);
  });
});

describe("TabBar move to main window", () => {
  it("REQ-TAB-140 offers the move only in a detached window", async () => {
    fireEvent.contextMenu(tabSelect("a.pdf"));
    expect(screen.queryByRole("menuitem", { name: t("tab.moveToMain") })).toBeNull();
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "Escape" });
    act(() => useStore.setState({ detachedWindow: true }));
    fireEvent.contextMenu(tabSelect("a.pdf"));
    fireEvent.click(screen.getByRole("menuitem", { name: t("tab.moveToMain") }));
    await vi.waitFor(() => expect(ipc.tabMove).toHaveBeenCalledWith(1));
  });
});

describe("TabBar group menu and drop", () => {
  const withGroup = () =>
    act(() => {
      useStore.setState({
        groups: [{ id: "g", name: "Work", color: "#c00000", collapsed: false }],
        tabs: [{ id: 1, title: "a.pdf", groupId: "g" }, { id: 2, title: "b.pdf", groupId: "g" }, { id: 3, title: "c.pdf" }],
        active: 1,
      });
    });
  const dropOn = (title: string, clientX: number, altKey = false) => {
    const el = screen.getByRole("button", { name: title }).closest(".tab")!;
    el.getBoundingClientRect = () => rect(0, 0, 100, 10);
    drag("c.pdf", el, clientX, 5, altKey);
  };

  it("REQ-TAB-113 right click on the group name opens the group menu", () => {
    withGroup();
    fireEvent.contextMenu(screen.getByText("Work"));
    expect(screen.getByRole("menu", { name: t("group.menu") })).not.toBeNull();
    expect(items().map((i) => i.textContent)).toEqual([t("group.rename"), t("group.menuColor"), t("group.collapse"), t("group.ungroupAll"), t("group.saveClose"), t("tab.closeGroup")]);
  });

  it("REQ-TAB-113 rename, color and ungroup actions work from the group menu", () => {
    withGroup();
    fireEvent.contextMenu(screen.getByText("Work"));
    fireEvent.click(items()[0]!);
    expect(useStore.getState().groupEdit).toEqual({ mode: "rename", tab: 1 });
    fireEvent.contextMenu(screen.getByText("Work"));
    fireEvent.click(items()[1]!);
    expect(useStore.getState().groupEdit).toEqual({ mode: "color", tab: 1 });
    fireEvent.contextMenu(screen.getByText("Work"));
    fireEvent.click(items()[3]!);
    expect(useStore.getState().tabs.every((x) => x.groupId === undefined)).toBe(true);
  });

  it("REQ-TAB-114 save and close stores only the tabs of the group", async () => {
    withGroup();
    fireEvent.contextMenu(screen.getByText("Work"));
    fireEvent.click(items()[4]!);
    await vi.waitFor(() => expect(ipc.groupSave).toHaveBeenCalled());
    const arg = (ipc.groupSave.mock.calls[0] as unknown as [{ tabs: { doc: number }[]; groups: { id: string }[] }])[0];
    expect(arg.tabs.map((x) => x.doc)).toEqual([1, 2]);
    expect(arg.groups.map((g) => g.id)).toEqual(["g"]);
  });

  it("REQ-TAB-112 dropping on the right half of a grouped last tab joins the group", () => {
    withGroup();
    dropOn("b.pdf", 60);
    const s = useStore.getState();
    expect(s.tabs.map((x) => [x.id, x.groupId])).toEqual([[1, "g"], [2, "g"], [3, "g"]]);
  });

  it("REQ-TAB-112 dropping on the outer rim of the last grouped tab stays outside without Alt", () => {
    withGroup();
    dropOn("b.pdf", 90);
    expect(useStore.getState().tabs.map((x) => [x.id, x.groupId])).toEqual([[1, "g"], [2, "g"], [3, undefined]]);
  });

  it("REQ-TAB-112 Alt drop at the group edge stays outside the group", () => {
    withGroup();
    dropOn("b.pdf", 80, true);
    expect(useStore.getState().tabs.map((x) => [x.id, x.groupId])).toEqual([[1, "g"], [2, "g"], [3, undefined]]);
  });

  it("REQ-TAB-100 a collapsed group keeps its label while its tabs hide", () => {
    withGroup();
    act(() => {
      useStore.setState({ active: 3, groups: [{ id: "g", name: "Work", color: "#c00000", collapsed: true }] });
    });
    expect(screen.getByText("Work")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "a.pdf" })).toBeNull();
    fireEvent.click(screen.getByText("Work"));
    expect(useStore.getState().groups[0]!.collapsed).toBe(false);
  });

  it("REQ-TAB-112 dropping on the left half of the group name places the tab outside before the group", () => {
    withGroup();
    const label = screen.getByText("Work");
    label.getBoundingClientRect = () => rect(0, 0, 100, 10);
    drag("c.pdf", label, 10, 5);
    expect(useStore.getState().tabs.map((x) => [x.id, x.groupId])).toEqual([[3, undefined], [1, "g"], [2, "g"]]);
  });

  it("REQ-TAB-100 collapsing keeps the open tab until another tab is activated", () => {
    withGroup();
    fireEvent.click(screen.getByText("Work"));
    expect(screen.queryByRole("button", { name: "b.pdf" })).toBeNull();
    expect(screen.getByRole("button", { name: "a.pdf" })).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "c.pdf" }));
    expect(screen.queryByRole("button", { name: "a.pdf" })).toBeNull();
    fireEvent.click(screen.getByText("Work"));
    expect(screen.getByRole("button", { name: "b.pdf" })).not.toBeNull();
  });
});

describe("tab bar area menu", () => {
  it("REQ-TAB-115 empty area opens menu with sort submenu on hover", () => {
    fireEvent.contextMenu(screen.getByRole("navigation"));
    expect(screen.getByRole("menu", { name: t("tab.areaMenu") })).toBeTruthy();
    fireEvent.mouseEnter(screen.getByRole("menuitem", { name: /Sort tabs/ }).parentElement!);
    fireEvent.click(screen.getByRole("menuitem", { name: "Name (Z–A)" }));
    expect(useStore.getState().tabs.map((x) => x.id)).toEqual([2, 1]);
    expect(screen.queryByRole("menu")).toBeNull();
  });
  it("REQ-TAB-115 right click on a tab keeps the tab menu", () => {
    fireEvent.contextMenu(tabSelect("a.pdf"));
    expect(menu()).toBeTruthy();
    expect(screen.queryByRole("menu", { name: t("tab.areaMenu") })).toBeNull();
  });
  it("REQ-TAB-115 open saved item opens the saved dialog", () => {
    fireEvent.contextMenu(screen.getByRole("navigation"));
    fireEvent.click(screen.getByRole("menuitem", { name: t("cmd.groupOpenSaved") }));
    expect(useStore.getState().groupEdit?.mode).toBe("saved");
  });
});

describe("TabBar tab rename", () => {
  const nameInput = () => screen.getByRole("textbox", { name: t("tab.name") });

  it("REQ-TAB-75 renames a tab on double-click and commits on Enter", () => {
    fireEvent.doubleClick(tabSelect("a.pdf"));
    fireEvent.change(nameInput(), { target: { value: "Intro" } });
    fireEvent.keyDown(nameInput(), { key: "Enter" });

    expect(useStore.getState().tabs[0]).toMatchObject({ id: 1, title: "a.pdf", name: "Intro" });
    expect(screen.getByRole("button", { name: "Intro" })).not.toBeNull();
    expect(screen.queryByRole("textbox", { name: t("tab.name") })).toBeNull();
  });

  it("REQ-TAB-75 starts the rename with F2 and cancels on Escape", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F2" });
    fireEvent.change(nameInput(), { target: { value: "Intro" } });
    fireEvent.keyDown(nameInput(), { key: "Escape" });

    expect(useStore.getState().tabs[0]!.name).toBeUndefined();
    expect(screen.getByRole("button", { name: "a.pdf" })).not.toBeNull();
  });

  it("REQ-TAB-75 commits on blur", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F2" });
    fireEvent.change(nameInput(), { target: { value: "Intro" } });
    fireEvent.blur(nameInput());

    expect(useStore.getState().tabs[0]!.name).toBe("Intro");
  });

  it("REQ-TAB-75 resets to the file name when the new name is empty", () => {
    act(() => useStore.getState().renameTab(1, "Intro"));
    fireEvent.keyDown(screen.getByRole("button", { name: "Intro" }), { key: "F2" });
    fireEvent.change(nameInput(), { target: { value: "   " } });
    fireEvent.keyDown(nameInput(), { key: "Enter" });

    expect(useStore.getState().tabs[0]!.name).toBeUndefined();
    expect(screen.getByRole("button", { name: "a.pdf" })).not.toBeNull();
  });

  it("REQ-TAB-75 starts the rename from the tab menu", () => {
    fireEvent.keyDown(tabSelect("a.pdf"), { key: "F10", shiftKey: true });
    fireEvent.click(items()[1]!);

    expect(nameInput()).not.toBeNull();
    expect(menu()).toBeNull();
  });
});
