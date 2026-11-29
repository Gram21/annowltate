// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useStore } from "../state/store";
import { Drag, Page } from "./Page";

const spies = vi.hoisted(() => ({ annotate: vi.fn(), inverseSearch: vi.fn() }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  annotate: spies.annotate,
  inverseSearch: spies.inverseSearch,
  loadTile: vi.fn(async () => null),
  loadLinks: vi.fn(async () => []),
  loadFields: vi.fn(async () => []),
}));

beforeEach(() => {
  spies.annotate.mockReset();
  spies.inverseSearch.mockReset();
  vi.stubGlobal("IntersectionObserver", class { observe() {} disconnect() {} });
  Element.prototype.setPointerCapture = () => undefined;
});

const drag = (el: Element, from: [number, number], to: [number, number]) => {
  fireEvent.pointerDown(el, { clientX: from[0], clientY: from[1], pointerId: 1 });
  fireEvent.pointerMove(el, { clientX: to[0], clientY: to[1], pointerId: 1 });
  fireEvent.pointerUp(el, { clientX: to[0], clientY: to[1], pointerId: 1 });
};

describe("Page inverse search", () => {
  it("REQ-SYN-50 searches the source on Ctrl+click and ignores a plain click", () => {
    useStore.setState({ zoom: 2 });
    const { container } = render(<Page doc={7} rev={0} page={3} width={100} height={100} />);
    const page = container.querySelector(".page")!;
    fireEvent.click(page, { clientX: 40, clientY: 20 });
    expect(spies.inverseSearch).not.toHaveBeenCalled();
    fireEvent.click(page, { clientX: 40, clientY: 20, ctrlKey: true });
    expect(spies.inverseSearch).toHaveBeenCalledWith(7, 3, 20, 10);
  });
});

describe("Drag", () => {
  const specs: [string, string, string][] = [
    ["REQ-FRM-120", "rect", "rectangle"],
    ["REQ-FRM-130", "ellipse", "ellipse"],
  ];
  for (const [req, tool, name] of specs) {
    it(`${req} creates a ${name} that spans the drag area`, () => {
      useStore.setState({ tool: tool as never });
      const { container } = render(<Drag doc={1} page={0} zoom={1} />);
      drag(container.querySelector(".drag")!, [10, 20], [110, 80]);
      expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind: tool, rect: [10, 20, 100, 60], points: [], text: "" });
    });
  }

  it("REQ-FRM-160 creates an ink annotation along the pointer path", () => {
    useStore.setState({ tool: "ink" });
    const { container } = render(<Drag doc={1} page={0} zoom={1} />);
    drag(container.querySelector(".drag")!, [10, 20], [110, 80]);
    const spec = spies.annotate.mock.calls[0]![2];
    expect(spec.kind).toBe("ink");
    expect(spec.points.length).toBeGreaterThanOrEqual(2);
  });

  it("REQ-FRM-90 creates a free text box at the drag point and saves the typed text on Enter", async () => {
    useStore.setState({ tool: "freetext" });
    const { container } = render(<Drag doc={1} page={0} zoom={1} />);
    drag(container.querySelector(".drag")!, [10, 20], [12, 22]);
    const box = container.querySelector("textarea")!;
    expect(document.activeElement).toBe(box);
    box.value = "Grüße";
    await act(async () => void fireEvent.keyDown(box, { key: "Enter" }));
    expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind: "freetext", rect: [10, 20, 120, 24], points: [], text: "Grüße" });
    expect(screen.queryByRole("textbox")).toBeNull();
  });
});
