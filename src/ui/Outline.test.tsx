// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { OutlineItem } from "../model/doc";
import { useStore } from "../state/store";
import { Outline } from "./Outline";

const items = vi.hoisted((): OutlineItem[] => []);

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadOutline: vi.fn(async () => items),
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
