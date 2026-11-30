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
