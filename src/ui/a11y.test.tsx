// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import type { ComponentType } from "react";
import { useStore } from "../state/store";
import { App } from "./App";
import { About } from "./About";
import { GroupDialog } from "./GroupDialog";
import { Meta } from "./Meta";
import { Pdfa } from "./Pdfa";
import { Drag } from "./Page";
import { Settings } from "./Settings";
import { SignAdd } from "./Signatures";
import { Unlock } from "./Unlock";

const initial = useStore.getState();

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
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
];

test.each(dialogs)("REQ-NFR-230 %s dialog has a label and every control in it has an accessible name", (_name, state, Dialog) => {
  act(() => useStore.setState(state));
  const { getByRole } = render(<Dialog />);
  const dialog = getByRole("dialog");
  expect(dialog.getAttribute("aria-label")).toBeTruthy();
  const unnamed = Array.from(dialog.querySelectorAll(controls)).filter((el) => !nameOf(el)).map((el) => el.outerHTML.slice(0, 120));
  expect(unnamed).toEqual([]);
});

afterEach(() => act(() => useStore.setState({ ...initial, tool: null }, true)));
