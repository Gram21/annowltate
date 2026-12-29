// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import type { ComponentType } from "react";
import { run, useStore } from "../state/store";
import { commands } from "../model/commands";
import { activeProfile, bindingsOf, defaultRibbon, menuOf } from "../model/profiles";
import { commandFor } from "../model/shortcuts";
import { App } from "./App";
import { About } from "./About";
import { GroupDialog } from "./GroupDialog";
import { Meta } from "./Meta";
import { Pdfa } from "./Pdfa";
import { Drag } from "./Page";
import { Settings } from "./Settings";
import { SignAdd } from "./Signatures";
import { Unlock } from "./Unlock";
import { UpdateDialog } from "./UpdateDialog";

const initial = useStore.getState();

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  subscribeMenu: () => undefined,
  loadRecent: vi.fn(async () => []),
}));

const controls = "button, input, select, textarea, [role=button], [role=tab], [role=menuitem], [role=checkbox], [role=switch]";

const nameOf = (el: Element) => {
  const byId = (el.getAttribute("aria-labelledby") ?? "").split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ");
  const labels = "labels" in el ? Array.from((el as HTMLInputElement).labels ?? []).map((l) => l.textContent ?? "").join(" ") : "";
  return [el.getAttribute("aria-label"), byId, labels, el.textContent, el.getAttribute("title")].join("").trim();
};

test("REQ-NFR-230 every control in the default window has an accessible name", () => {
  const { container } = render(<App />);
  const all = Array.from(container.querySelectorAll(controls));
  expect(all.length).toBeGreaterThan(10);
  const unnamed = all.filter((el) => !nameOf(el)).map((el) => el.outerHTML.slice(0, 120));
  expect(unnamed).toEqual([]);
});

test("REQ-NFR-230 names the sticky-note text box", () => {
  act(() => useStore.setState({ tool: "note" }));
  const { container } = render(<Drag doc={1} page={0} zoom={1} />);
  const layer = container.querySelector(".drag") as HTMLElement;
  layer.setPointerCapture = vi.fn();
  fireEvent.pointerDown(layer, { clientX: 40, clientY: 60 });
  fireEvent.pointerUp(layer, { clientX: 40, clientY: 60 });
  const box = container.querySelector("textarea.notebox") as HTMLTextAreaElement;
  expect(box).toBeTruthy();
  expect(nameOf(box)).toBe("Sticky note text");
});

type State = Partial<ReturnType<typeof useStore.getState>>;
const dialogs: [string, State, ComponentType][] = [
  ["Settings", { settingsOpen: true }, Settings],
  ["group", { groupEdit: { mode: "rename", tab: 0 } }, GroupDialog],
  ["metadata", { meta: ["T", "A", "S", "K"] }, Meta],
  ["PDF/A", { pdfa: { blockers: [], ghostscript: false, unicode: false, removed: null, error: null } }, Pdfa],
  ["signature", { signAdd: true }, SignAdd],
  ["about", { aboutOpen: true }, About],
  ["unlock", { unlock: { doc: 1, name: "a.pdf", wrong: false } }, Unlock],
  ["update details", { updateDetailsOpen: true, update: { ...initial.update, phase: "available", version: "0.8.0", notesStatus: "loaded", releaseNotes: [{ version: "0.8.0", date: "2026-12-29", body: "### Added\n- Fast" }] } }, UpdateDialog],
];

test.each(dialogs)("REQ-NFR-230 %s dialog has a label and every control in it has an accessible name in en and de", (_name, state, Dialog) => {
  for (const locale of ["en", "de"]) {
    act(() => useStore.setState({ ...state, locale }));
    const { getByRole, unmount } = render(<Dialog />);
    const dialog = getByRole("dialog");
    expect(dialog.getAttribute("aria-label"), locale).toBeTruthy();
    const unnamed = Array.from(dialog.querySelectorAll(controls)).filter((el) => !nameOf(el)).map((el) => el.outerHTML.slice(0, 120));
    expect(unnamed, locale).toEqual([]);
    unmount();
  }
});

const openDoc = (state: State = {}) => {
  vi.stubGlobal("IntersectionObserver", class { observe() {} disconnect() {} });
  act(() => {
    useStore.setState({
      tabs: [{ id: 3, title: "a.pdf" }],
      active: 3,
      docs: { 3: { id: 3, rev: 0, title: "a.pdf", pages: [{ width: 612, height: 792 }, { width: 612, height: 792 }], labels: ["i", "1"] } },
      ...state,
    });
  });
};

const unnamedIn = (root: ParentNode) => Array.from(root.querySelectorAll(controls)).filter((el) => !nameOf(el)).map((el) => el.outerHTML.slice(0, 120));

test.each(["en", "de"])("REQ-NFR-230 open document window names every control in %s", (locale) => {
  openDoc({ locale });
  const { container } = render(<App />);
  expect(container.querySelectorAll(".thumb").length).toBe(2);
  expect(unnamedIn(container)).toEqual([]);
});

test.each([
  ["grid", { mode: "grid" }],
  ["outline", { panel: "outline" }],
  ["annotations", { panel: "annotations" }],
  ["organize ribbon", { ribbon: "organize" }],
  ["forms ribbon", { ribbon: "forms" }],
  ["sign ribbon", { ribbon: "sign" }],
  ["find bar", { findOpen: true }],
] as const)(
  "REQ-NFR-230 open document window in %s names every control",
  (_name, state) => {
    openDoc(state);
    const { container } = render(<App />);
    expect(unnamedIn(container)).toEqual([]);
  },
);

test("REQ-NFR-230 every menu and tab menu item has an accessible name", () => {
  openDoc();
  const { container } = render(<App />);
  const menus = Array.from(container.querySelectorAll<HTMLButtonElement>("nav.menubar > .menu > button"));
  expect(menus.length).toBeGreaterThan(3);
  for (const button of menus) {
    fireEvent.click(button);
    const items = Array.from(container.querySelectorAll("[role=menuitem]"));
    expect(items.length, button.textContent ?? "").toBeGreaterThan(0);
    expect(items.filter((el) => !nameOf(el) || el.tagName !== "BUTTON")).toEqual([]);
    fireEvent.click(button);
  }
  fireEvent.contextMenu(container.querySelector(".tab")!);
  const tabItems = Array.from(container.querySelectorAll("[role=menuitem]"));
  expect(tabItems.length).toBeGreaterThan(0);
  expect(tabItems.filter((el) => !nameOf(el))).toEqual([]);
});

const keyEvent = (combo: string) => {
  const m = /^mod\+(shift\+)?(.+)$/.exec(combo)!;
  return { key: m[2]!, ctrlKey: true, metaKey: false, shiftKey: !!m[1], altKey: false };
};

test("REQ-NFR-210 every command has a working shortcut or a menu, toolbar or ribbon control", () => {
  const profile = activeProfile(useStore.getState().settings);
  const bindings = bindingsOf(profile);
  const broken = Object.entries(profile.shortcuts).flatMap(([id, keys]) => keys.filter((k) => commandFor(keyEvent(k), false, bindings) !== id).map((k) => `${id} ${k}`));
  expect(broken).toEqual([]);
  const surfaces = new Set([...profile.toolbar.flat(), ...Object.values(profile.ribbon ?? defaultRibbon).flat(2), ...menuOf(profile).flatMap(([, ids]) => ids)]);
  const unreachable = Object.keys(commands).filter((id) => !surfaces.has(id) && !profile.shortcuts[id]?.length);
  expect(unreachable).toEqual([]);
});

test("REQ-NFR-210 the window has no positive tab index and one ribbon tab in the tab order", () => {
  openDoc();
  const { container } = render(<App />);
  const positive = Array.from(container.querySelectorAll("[tabindex]")).filter((el) => Number(el.getAttribute("tabindex")) > 0);
  expect(positive).toEqual([]);
  const ribbonStops = Array.from(container.querySelectorAll("[role=tab]")).filter((el) => el.getAttribute("tabindex") === "0");
  expect(ribbonStops.length).toBe(1);
});

test("REQ-NFR-340 page thumbnails expose the selected pages and the current page", () => {
  openDoc();
  act(() => useStore.getState().pickPage(1, { toggle: false, range: false }));
  const { container } = render(<App />);
  const thumbs = Array.from(container.querySelectorAll<HTMLButtonElement>(".sidebar .thumb"));
  expect(thumbs.map((t) => t.getAttribute("aria-pressed"))).toEqual(["false", "true"]);
  expect(thumbs.map((t) => t.getAttribute("aria-current"))).toEqual([null, "page"]);
});

test("REQ-NFR-350 the find result count is a status message", () => {
  openDoc({ findOpen: true, find: { doc: 3, query: "a", hits: [], index: 0 } });
  const { container } = render(<App />);
  expect(container.querySelector(".findbar [role=status]")?.textContent).toBe("0 / 0");
});

test("REQ-NFR-260 the document language follows the active locale", () => {
  act(() => useStore.setState({ locale: "de" }));
  render(<App />);
  expect(document.documentElement.lang).toBe("de");
  act(() => useStore.setState({ locale: "en" }));
  expect(document.documentElement.lang).toBe("en");
});

afterEach(() => act(() => useStore.setState({ ...initial, tool: null }, true)));

test("REQ-NFR-370 the window has one level 1 heading", () => {
  const { container } = render(<App />);
  const headings = container.querySelectorAll("h1");
  expect(headings).toHaveLength(1);
  expect(headings[0]!.textContent).toBe("annowltate");
});

test("REQ-NFR-370 settings headings start at level 2 and do not skip a level", () => {
  act(() => useStore.setState({ settingsOpen: true }));
  const { container } = render(<Settings />);
  const levels = Array.from(container.querySelectorAll("h1, h2, h3, h4, h5, h6")).map((h) => Number(h.tagName[1]));
  expect(levels[0]).toBe(2);
  levels.slice(1).forEach((level, i) => expect(level - levels[i]!).toBeLessThanOrEqual(1));
});

test("REQ-VIW-302 the sidebar close button hides the sidebar and the sidebar command shows it again", () => {
  openDoc();
  const { container } = render(<App />);
  fireEvent.click(container.querySelector<HTMLButtonElement>(".sidebar .dialog-close")!);
  expect(useStore.getState().sidebar).toBe(false);
  expect(container.querySelector(".sidebar")).toBeNull();
  act(() => run("sidebar"));
  expect(container.querySelector(".sidebar")).not.toBeNull();
});

test("REQ-VIW-303 sidebar tabs switch between pages, outline and annotations", () => {
  openDoc();
  const { container } = render(<App />);
  const tabs = Array.from(container.querySelectorAll<HTMLButtonElement>(".sidebar [role=tab]"));
  expect(tabs.map((b) => b.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
  fireEvent.click(tabs[1]!);
  expect(useStore.getState().panel).toBe("outline");
  fireEvent.click(tabs[2]!);
  expect(useStore.getState().panel).toBe("annotations");
  fireEvent.click(tabs[0]!);
  expect(useStore.getState().panel).toBe("thumbs");
});

test("REQ-VIW-311 window.new is a command with a file menu entry", () => {
  expect(commands["window.new"]).toBeTruthy();
  expect(menuOf(activeProfile(useStore.getState().settings)).find(([m]) => m === "file")![1]).toContain("window.new");
});
