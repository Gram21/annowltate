// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { App } from "./App";

const closeDoc = vi.hoisted(() => vi.fn(async () => undefined));
const conflictActions = vi.hoisted(() => ({ reloadFromDisk: vi.fn(async () => undefined), keepEdits: vi.fn(), run: vi.fn() }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  subscribeMenu: () => undefined,
  loadRecent: vi.fn(async () => []),
  loadTile: vi.fn(async () => null),
  loadLinks: vi.fn(async () => []),
  loadFields: vi.fn(async () => []),
  loadTextRects: vi.fn(async () => []),
  loadPageText: vi.fn(async () => ""),
  closeDoc,
  ...conflictActions,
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

describe("conflict banner", () => {
  it("REQ-LIV-100 offers reload, save as and keep my edits when the file changed under unsaved edits", () => {
    act(() => useStore.setState({ tabs: [{ id: 7, title: "a.pdf" }], active: 7, docs: { 7: { id: 7, rev: 0, title: "a.pdf", pages: [] } }, conflict: { 7: true } }));
    render(<App />);
    const banner = within(screen.getByText(t("error.conflict")).closest(".banner") as HTMLElement);
    fireEvent.click(banner.getByRole("button", { name: t("conflict.reload") }));
    expect(conflictActions.reloadFromDisk).toHaveBeenCalledWith(7);
    fireEvent.click(banner.getByRole("button", { name: t("conflict.saveAs") }));
    expect(conflictActions.run).toHaveBeenCalledWith("saveAs");
    fireEvent.click(banner.getByRole("button", { name: t("conflict.keep") }));
    expect(conflictActions.keepEdits).toHaveBeenCalledWith(7);
  });

  it("REQ-LIV-110 shows a notice with a switch while live reload is off", () => {
    act(() => useStore.setState({ tabs: [{ id: 7, title: "a.pdf" }], active: 7, docs: { 7: { id: 7, rev: 0, title: "a.pdf", pages: [] } }, liveOff: { 7: true } }));
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: t("live.turnOn") }));
    expect(conflictActions.run).toHaveBeenCalledWith("liveReload");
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

describe("XFA notice", () => {
  const openDoc = (xfa: boolean) => {
    act(() => {
      useStore.setState({
        tabs: [{ id: 7, title: "a.pdf" }],
        active: 7,
        docs: { 7: { id: 7, rev: 1, title: "a.pdf", pages: [], xfa } },
      });
    });
    render(<App />);
  };

  it("REQ-FRM-60 shows a notice when the document has an XFA form", () => {
    openDoc(true);

    expect(screen.getByText(t("xfa.notice"))).toBeTruthy();
  });

  it("REQ-FRM-60 shows no XFA notice for a document without XFA", () => {
    openDoc(false);

    expect(screen.queryByText(t("xfa.notice"))).toBeNull();
  });
});

describe("live reload scroll", () => {
  it("REQ-LIV-50 reload restores the scroll offset of the document", () => {
    act(() => useStore.setState({ tabs: [{ id: 7, title: "a.pdf" }], active: 7, docs: { 7: { id: 7, rev: 0, title: "a.pdf", pages: [] } } }));
    const { container } = render(<App />);
    const view = container.querySelector<HTMLElement>("main.view")!;
    act(() => useStore.getState().setScroll(7, 240));
    expect(view.scrollTop).toBe(0);

    act(() => useStore.getState().upsert({ id: 7, rev: 1, title: "a.pdf", pages: [] }, false));

    expect(view.scrollTop).toBe(240);
  });

  it("REQ-VIW-213 marks the app as presenting so the interface is hidden", () => {
    const { container } = render(<App />);
    expect(container.querySelector(".app.presenting")).toBeNull();
    act(() => useStore.setState({ presentation: { doc: 1, mode: "continuous", returnMode: "continuous", zoom: 1, current: 0, fullscreen: false } }));
    expect(container.querySelector(".app.presenting")).not.toBeNull();
  });
});

describe("ribbon toggle", () => {
  it("REQ-VIW-392 the toggle hides and shows the ribbon panel and a tab click shows it", () => {
    localStorage.removeItem("ribbonHidden");
    render(<App />);
    const panel = () => document.getElementById("ribbon-panel")!;
    expect(panel().hidden).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: t("ribbon.hide") }));
    expect(panel().hidden).toBe(true);
    expect(localStorage.getItem("ribbonHidden")).toBe("1");
    fireEvent.click(screen.getByRole("button", { name: t("ribbon.show") }));
    expect(panel().hidden).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: t("ribbon.hide") }));
    fireEvent.click(screen.getAllByRole("tab")[0]!);
    expect(panel().hidden).toBe(false);
  });
});

describe("windowed pages", () => {
  it("REQ-NFR-30 mounts tiles and overlays only for pages near the viewport, in the view and in the thumbnails", () => {
    const watchers: { root: Element; cb: (e: Partial<IntersectionObserverEntry>[]) => void; els: Element[] }[] = [];
    vi.stubGlobal("IntersectionObserver", class {
      w: (typeof watchers)[number];
      constructor(cb: (e: Partial<IntersectionObserverEntry>[]) => void, opts?: IntersectionObserverInit) {
        this.w = { root: opts?.root as Element, cb, els: [] };
        if (opts?.root) watchers.push(this.w);
      }
      observe(el: Element) { this.w.els.push(el); }
      disconnect() {}
    });
    const pages = Array.from({ length: 30 }, () => ({ width: 600, height: 800, label: "" }));
    act(() => useStore.setState({ tabs: [{ id: 7, title: "a.pdf" }], active: 7, current: 0, sidebar: true, panel: "thumbs", docs: { 7: { id: 7, rev: 1, title: "a.pdf", pages } } }));
    render(<App />);
    const canvases = (el: Element | null) => el!.querySelectorAll("canvas").length;
    const near = (root: Element) => watchers.find((w) => w.root === root && w.els.some((el) => el.matches(".page")))!;
    const show = (root: Element, n: number) => act(() => near(root).cb(near(root).els.map((target) => ({ target, isIntersecting: (target as HTMLElement).dataset.page === String(n) }))));
    const main = document.querySelector("main")!;
    const side = document.querySelector("aside")!;
    const thumb = (n: number) => side.querySelector(`[data-page="${n}"]`);

    expect(canvases(document.getElementById("page-20"))).toBe(0);
    expect(canvases(thumb(20))).toBe(0);
    show(main, 20);
    show(side, 20);
    expect(canvases(document.getElementById("page-20"))).toBeGreaterThan(0);
    expect(canvases(thumb(20))).toBeGreaterThan(0);
    cleanup();
    vi.unstubAllGlobals();
  });
});
