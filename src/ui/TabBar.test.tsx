// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, createEvent, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { TabBar } from "./TabBar";

const ipc = vi.hoisted(() => ({ tabDetach: vi.fn(() => Promise.resolve()) }));
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), tabDetach: ipc.tabDetach }));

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
    expect(items().map((i) => i.textContent)).toEqual([t("tab.pin"), t("tab.group")]);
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

    fireEvent.keyDown(first!, { key: "ArrowDown" });
    expect(document.activeElement).toBe(second);
    fireEvent.keyDown(second!, { key: "ArrowDown" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first!, { key: "ArrowUp" });
    expect(document.activeElement).toBe(second);
    fireEvent.keyDown(second!, { key: "Home" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first!, { key: "End" });
    expect(document.activeElement).toBe(second);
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
    expect(items().map((i) => i.textContent)).toEqual([t("tab.pin"), t("tab.ungroup"), t("tab.closeGroup")]);
  });
});

describe("TabBar detach by drag", () => {
  const tabElement = (title: string) => tabSelect(title).closest(".tab")!;
  const dragEndAt = (el: Element, clientX: number, clientY: number, dropEffect: string) => {
    const event = createEvent.dragEnd(el, { dataTransfer: { dropEffect } });
    Object.defineProperties(event, { clientX: { value: clientX }, clientY: { value: clientY } });
    fireEvent(el, event);
  };

  it("REQ-TAB-130 dropping a tab outside the tab bar detaches it", async () => {
    ipc.tabDetach.mockClear();
    dragEndAt(tabElement("b.pdf"), 500, 500, "none");

    await vi.waitFor(() => expect(ipc.tabDetach).toHaveBeenCalledWith(2));
    await vi.waitFor(() => expect(useStore.getState().tabs.map((x) => x.id)).toEqual([1]));
  });

  it("REQ-TAB-130 a drop that another tab accepts keeps the tab", () => {
    ipc.tabDetach.mockClear();
    dragEndAt(tabElement("b.pdf"), 500, 500, "move");

    expect(ipc.tabDetach).not.toHaveBeenCalled();
    expect(useStore.getState().tabs.map((x) => x.id)).toEqual([1, 2]);
  });
});
