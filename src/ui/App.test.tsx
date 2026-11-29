// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { App } from "./App";

const closeDoc = vi.hoisted(() => vi.fn(async () => undefined));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  loadRecent: vi.fn(async () => []),
  closeDoc,
}));

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

const showPlaceholder = (missing: boolean, relocate = vi.fn()) => {
  act(() => {
    useStore.setState({
      tabs: [{ id: 7, title: "a.pdf" }],
      active: 7,
      placeholders: { 7: { path: "/x/a.pdf", missing } },
      relocate,
    });
  });
  render(<App />);
  return relocate;
};

beforeEach(() => {
  useStore.setState(initial, true);
  closeDoc.mockClear();
});

describe("placeholder tab view", () => {
  it("REQ-TAB-170 shows notice, path, relocate and close for a missing file", () => {
    const relocate = showPlaceholder(true);

    expect(screen.getByText(t("tab.missing"))).toBeTruthy();
    expect(screen.getByText("/x/a.pdf")).toBeTruthy();
    const view = within(screen.getByRole("status"));
    fireEvent.click(view.getByRole("button", { name: t("tab.relocate") }));
    expect(relocate).toHaveBeenCalledWith(7);
    fireEvent.click(view.getByRole("button", { name: t("tab.close") }));
    expect(closeDoc).toHaveBeenCalledWith(7);
  });

  it("REQ-TAB-180 shows only a loading notice for a pending background tab", () => {
    showPlaceholder(false);

    expect(screen.getByText(t("tab.loading"))).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("tab.relocate") })).toBeNull();
    expect(screen.queryByText(t("tab.missing"))).toBeNull();
  });
});

describe("wheel zoom", () => {
  it("REQ-VIW-130 Ctrl or Cmd plus wheel zooms the view and a plain wheel does not", () => {
    showPlaceholder(false);
    const view = document.querySelector("main.view")!;
    act(() => useStore.setState({ zoom: 1 }));
    fireEvent.wheel(view, { deltaY: -100 });
    expect(useStore.getState().zoom).toBe(1);
    fireEvent.wheel(view, { deltaY: -100, ctrlKey: true });
    expect(useStore.getState().zoom).toBeGreaterThan(1);
    fireEvent.wheel(view, { deltaY: 100, metaKey: true });
    expect(useStore.getState().zoom).toBeCloseTo(1);
  });
});

describe("theme and page rendering attributes", () => {
  const root = document.documentElement;

  it("REQ-CFG-20 system theme leaves the OS media query in charge and an explicit theme overrides it", () => {
    render(<App />);
    act(() => useStore.setState({ theme: "system" }));
    expect(root.hasAttribute("data-theme")).toBe(false);
    act(() => useStore.setState({ theme: "dark" }));
    expect(root.dataset.theme).toBe("dark");
    act(() => useStore.setState({ theme: "system" }));
    expect(root.hasAttribute("data-theme")).toBe(false);
  });

  it("REQ-CFG-30 view.invertPages toggles inverted page rendering that restores hues", () => {
    render(<App />);
    act(() => useStore.setState({ invertPages: true }));
    expect(root.hasAttribute("data-invert")).toBe(true);
    act(() => useStore.setState({ invertPages: false }));
    expect(root.hasAttribute("data-invert")).toBe(false);
  });
});
