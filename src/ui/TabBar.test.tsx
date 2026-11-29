// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { TabBar } from "./TabBar";

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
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
