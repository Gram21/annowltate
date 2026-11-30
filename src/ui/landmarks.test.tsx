// @vitest-environment jsdom
import { afterEach, expect, test, vi } from "vitest";
import { act, render } from "@testing-library/react";
import { useStore } from "../state/store";
import { App } from "./App";

const initial = useStore.getState();

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  subscribeMenu: () => undefined,
  loadRecent: vi.fn(async () => []),
}));

const landmarks = "header, nav, main, aside, footer, [role=banner], [role=navigation], [role=main], [role=complementary], [role=contentinfo], [role=region], [role=search]";

const named = (el: Element) => {
  const ids = (el.getAttribute("aria-labelledby") ?? "").split(/\s+/);
  return Boolean(el.getAttribute("aria-label")?.trim()) || ids.some((id) => document.getElementById(id)?.textContent?.trim());
};

const openDoc = (state: Partial<ReturnType<typeof useStore.getState>> = {}) => {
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

afterEach(() => act(() => useStore.setState({ ...initial, tool: null }, true)));

test.each(["en", "de"])("REQ-NFR-370 every landmark in the open document window has an accessible name in %s", (locale) => {
  for (const panel of ["thumbs", "outline", "annotations"] as const) {
    openDoc({ locale, panel });
    const { container, unmount } = render(<App />);
    const found = Array.from(container.querySelectorAll(landmarks));
    expect(found.map((el) => el.tagName.toLowerCase()), panel).toEqual(expect.arrayContaining(["header", "nav", "main", "aside"]));
    expect(found.filter((el) => !named(el)).map((el) => el.outerHTML.slice(0, 120)), panel).toEqual([]);
    unmount();
  }
});

test.each(["en", "de"])("REQ-NFR-370 every landmark in the empty window has an accessible name in %s", (locale) => {
  act(() => useStore.setState({ locale }));
  const { container } = render(<App />);
  const found = Array.from(container.querySelectorAll(landmarks));
  expect(found.map((el) => el.tagName.toLowerCase())).toEqual(expect.arrayContaining(["header", "nav", "main"]));
  expect(found.filter((el) => !named(el)).map((el) => el.outerHTML.slice(0, 120))).toEqual([]);
});
