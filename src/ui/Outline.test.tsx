// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { OutlineItem } from "../model/doc";
import { useStore } from "../state/store";
import { Outline } from "./Outline";

const items = vi.hoisted((): OutlineItem[] => []);
const loadTile = vi.hoisted(() => vi.fn(async () => ({ width: 512, height: 512 })));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadOutline: vi.fn(async () => items),
  loadTile,
  loadTextWords: vi.fn(async () => []),
}));

const item = (title: string, page: number | null, children: OutlineItem[] = []): OutlineItem => ({ title, page, children });

const scrolls = vi.fn();

beforeEach(() => {
  items.splice(0, items.length, item("Intro", 0), item("Methods", 4, [item("Setup", 5)]));
  useStore.setState({ current: 0 });
  scrolls.mockReset();
  Element.prototype.scrollIntoView = function (this: Element, opts?: ScrollIntoViewOptions) {
    scrolls(this.textContent, opts);
  };
  vi.stubGlobal("matchMedia", (q: string) => ({ matches: false, media: q }));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

const current = () => screen.getAllByRole("button").filter((b) => b.getAttribute("aria-current"));

describe("REQ-VIW-300 outline follows the current page", () => {
  it("marks the entry of the current page as current", async () => {
    render(<Outline doc={1} rev={0} empty="none" />);
    await waitFor(() => expect(current().map((b) => b.textContent)).toEqual(["Intro"]));
    expect(current()[0]!.getAttribute("aria-current")).toBe("location");
  });

  it("moves the mark and scrolls the new entry into view when the page changes", async () => {
    render(<Outline doc={1} rev={0} empty="none" />);
    await waitFor(() => expect(current()).toHaveLength(1));
    scrolls.mockClear();
    useStore.setState({ current: 5 });
    await waitFor(() => expect(current().map((b) => b.textContent)).toEqual(["Setup"]));
    expect(scrolls).toHaveBeenLastCalledWith("Setup", { block: "center", behavior: "smooth" });
  });

  it("does not scroll again while the page stays the same", async () => {
    const { rerender } = render(<Outline doc={1} rev={0} empty="none" />);
    await waitFor(() => expect(current()).toHaveLength(1));
    scrolls.mockClear();
    rerender(<Outline doc={1} rev={0} empty="none" />);
    expect(scrolls).not.toHaveBeenCalled();
  });

  it("scrolls without animation when reduced motion is requested", async () => {
    vi.stubGlobal("matchMedia", (q: string) => ({ matches: q.includes("reduce"), media: q }));
    render(<Outline doc={1} rev={0} empty="none" />);
    await waitFor(() => expect(scrolls).toHaveBeenCalledWith("Intro", { block: "center", behavior: "auto" }));
  });
});

describe("REQ-VIW-301 outline tree collapses", () => {
  it("hides children until expanded and toggles", async () => {
    render(<Outline doc={1} rev={0} empty="none" />);
    await waitFor(() => expect(screen.getByText("Methods")).toBeTruthy());
    expect(screen.queryByText("Setup")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /Expand Methods/ }));
    expect(screen.getByText("Setup")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Collapse Methods/ }));
    expect(screen.queryByText("Setup")).toBeNull();
  });

  it("expands ancestors of the current entry", async () => {
    useStore.setState({ current: 5 });
    render(<Outline doc={1} rev={0} empty="none" />);
    await waitFor(() => expect(screen.getByText("Setup")).toBeTruthy());
  });
});

describe("REQ-VIW-285 outline entries preview their destination", () => {
  it("shows the band of the target page while the pointer rests on an entry, and jumps to the destination's position", async () => {
    items.splice(0, items.length, { title: "Results", page: 2, left: 72, top: 400, children: [] });
    const jumpTo = vi.fn();
    useStore.setState({ docs: { 1: { id: 1, rev: 0, title: "t", pages: [0, 1, 2].map(() => ({ width: 595, height: 842 })) } }, jumpTo });
    HTMLCanvasElement.prototype.getContext = vi.fn(() => ({ putImageData: vi.fn() })) as unknown as HTMLCanvasElement["getContext"];
    render(<Outline doc={1} rev={0} empty="none" />);
    const entry = await screen.findByRole("button", { name: "Results" });
    fireEvent.pointerEnter(entry);
    await waitFor(() => expect(screen.getByTestId("link-preview").querySelector("canvas")).not.toBeNull());
    expect(loadTile).toHaveBeenCalledWith(1, 0, 2, expect.any(Number), 0, expect.any(Number));
    fireEvent.pointerDown(entry);
    fireEvent.click(entry);
    expect(jumpTo).toHaveBeenCalledWith(2, 400);
    expect(screen.queryByTestId("link-preview")).toBeNull();
  });
});
