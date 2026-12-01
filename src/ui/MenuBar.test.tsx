// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { MenuBar } from "./MenuBar";

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();
const title = (key: Parameters<typeof translate>[1]) => screen.getByRole("button", { name: t(key) });

beforeEach(() => {
  useStore.setState({ ...initial, locale: "en" }, true);
});

describe("REQ-CFG-110 menu bar hover", () => {
  it("opens no menu when the pointer enters a title while all menus are closed", () => {
    render(<MenuBar />);
    fireEvent.pointerEnter(title("menu.file").parentElement!);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("switches to the hovered menu while another menu is open", () => {
    render(<MenuBar />);
    fireEvent.click(title("menu.file"));
    expect(screen.getByRole("menu", { name: t("menu.file") })).toBeTruthy();
    fireEvent.pointerEnter(title("menu.edit").parentElement!);
    expect(screen.queryByRole("menu", { name: t("menu.file") })).toBeNull();
    expect(screen.getByRole("menu", { name: t("menu.edit") })).toBeTruthy();
  });
});

describe("REQ-CFG-110 menu bar outside click", () => {
  it("closes the open menu on a pointer press outside, even when the target stops propagation", () => {
    render(
      <>
        <MenuBar />
        <div data-testid="page" onPointerDown={(e) => e.stopPropagation()} />
      </>,
    );
    fireEvent.click(title("menu.file"));
    expect(screen.getByRole("menu")).toBeTruthy();
    fireEvent.pointerDown(screen.getByTestId("page"));
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("closes the open menu when the window loses focus", () => {
    render(<MenuBar />);
    fireEvent.click(title("menu.file"));
    fireEvent.blur(window);
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("REQ-CFG-110 menu bar grouping", () => {
  it("separates the groups of a menu", () => {
    render(<MenuBar />);
    fireEvent.click(title("menu.file"));
    expect(screen.getAllByRole("separator").length).toBeGreaterThan(0);
  });

  it("lists settings in their own menu, not under tools", () => {
    render(<MenuBar />);
    fireEvent.click(title("menu.settings"));
    expect(screen.getByRole("menuitem", { name: t("cmd.settings") })).toBeTruthy();
    fireEvent.click(title("menu.tools"));
    expect(screen.queryByRole("menuitem", { name: t("cmd.settings") })).toBeNull();
  });
});
