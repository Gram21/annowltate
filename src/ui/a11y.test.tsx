// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import { useStore } from "../state/store";
import { App } from "./App";
import { Drag } from "./Page";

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

afterEach(() => act(() => useStore.setState({ tool: null })));
