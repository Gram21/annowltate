// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { loadTile, useStore } from "../state/store";
import { Drag, Page } from "./Page";

const spies = vi.hoisted(() => ({ annotate: vi.fn(), inverseSearch: vi.fn(), move: vi.fn(), resize: vi.fn(), remove: vi.fn(), erase: vi.fn(), sign: vi.fn(), markup: vi.fn(), redact: vi.fn(), style: vi.fn(), hit: vi.fn(), unit: vi.fn(), rects: vi.fn(), markSel: vi.fn(), copy: vi.fn(), selectPage: vi.fn(), moveSel: vi.fn() }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  annotate: spies.annotate,
  inverseSearch: spies.inverseSearch,
  moveAnnotation: spies.move,
  resizeAnnotation: spies.resize,
  deleteAnnotation: spies.remove,
  eraseAt: spies.erase,
  placeSignature: spies.sign,
  applyMarkup: spies.markup,
  markArea: spies.redact,
  restyleAnnotation: spies.style,
  hitText: spies.hit,
  selectUnit: spies.unit,
  loadTextRects: spies.rects,
  markSelection: spies.markSel,
  copySelection: spies.copy,
  selectPage: spies.selectPage,
  moveSelection: spies.moveSel,
  announceSelection: vi.fn(),
  loadTile: vi.fn(async () => null),
  loadLinks: vi.fn(async () => []),
  loadFields: vi.fn(async () => []),
}));

beforeEach(() => {
  spies.annotate.mockReset();
  spies.inverseSearch.mockReset();
  vi.stubGlobal("IntersectionObserver", class { observe() {} disconnect() {} });
  Element.prototype.setPointerCapture = () => undefined;
  document.elementFromPoint = () => null;
  spies.hit.mockImplementation(async (_doc: number, page: number, x: number) => ({ page, index: Math.round(x) }));
  spies.rects.mockImplementation(async () => [[0, 0, 10, 10]]);
  for (const m of [spies.hit, spies.unit, spies.rects, spies.markSel, spies.copy, spies.selectPage, spies.moveSel]) m.mockClear();
  useStore.setState({ textSel: null, tool: null });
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

describe("Page tiles", () => {
  it("REQ-NFR-30 sizes each tile canvas to its tile before it loads, so any visible part of it triggers the load", () => {
    useStore.setState({ zoom: 1 });
    vi.stubGlobal("devicePixelRatio", 2);
    const { container } = render(<Page doc={1} rev={0} page={0} width={600} height={300} />);
    const sizes = [...container.querySelectorAll<HTMLCanvasElement>("canvas:not(.backdrop)")].map((c) => [c.style.left, c.style.width, c.style.height]);
    expect(sizes).toEqual([
      ["0px", "256px", "256px"],
      ["256px", "256px", "256px"],
      ["512px", "88px", "256px"],
      ["0px", "256px", "44px"],
      ["256px", "256px", "44px"],
      ["512px", "88px", "44px"],
    ]);
  });

  it("REQ-NFR-30 keeps one low-resolution page image under the tiles across zoom changes, so no white area shows while tiles load", () => {
    useStore.setState({ zoom: 1 });
    vi.mocked(loadTile).mockClear();
    const { container } = render(<Page doc={1} rev={0} page={0} width={600} height={300} />);
    const backdrop = container.querySelector("canvas.backdrop");
    expect(backdrop).toBe(container.querySelector("canvas"));
    expect(vi.mocked(loadTile).mock.calls[0]?.slice(0, 6)).toEqual([1, 0, 0, 512 / 600, 0, 0]);
    act(() => useStore.setState({ zoom: 2 }));
    expect(container.querySelector("canvas.backdrop")).toBe(backdrop);
    expect(loadTile).toHaveBeenCalledTimes(1);
  });

  it("REQ-NFR-30 starts loading tiles before they scroll into the page view and shares one observer per root", () => {
    const roots: (Element | Document | null | undefined)[] = [];
    vi.stubGlobal("IntersectionObserver", class {
      constructor(_cb: unknown, opts?: IntersectionObserverInit) {
        roots.push(opts?.root);
      }
      observe() {}
      unobserve() {}
      disconnect() {}
    });
    useStore.setState({ zoom: 1 });
    vi.stubGlobal("devicePixelRatio", 2);
    const { container } = render(<div className="view"><Page doc={1} rev={0} page={0} width={600} height={300} /></div>);
    expect(container.querySelectorAll("canvas:not(.backdrop)").length).toBe(6);
    expect(roots).toEqual([container.querySelector(".view")]);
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

describe("REQ-NFR-210 keyboard placement", () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = () => undefined;
    for (const m of [spies.move, spies.resize, spies.remove, spies.erase, spies.sign, spies.markup, spies.redact, spies.style]) m.mockReset();
    useStore.setState({ zoom: 1, active: 1, current: 0, tool: null, keys: null, keyText: null, annotSel: null, announce: "" });
  });
  const page = () => document.querySelector<HTMLElement>(".page")!;
  const press = (key: string, init: KeyboardEventInit = {}) => fireEvent.keyDown(page(), { key, ...init });

  it("REQ-NFR-210 places a rectangle from two virtual cursor points and announces it", () => {
    useStore.setState({ tool: "rect" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    expect(page().tabIndex).toBe(0);
    press("Enter");
    press("ArrowRight", { shiftKey: true });
    press("ArrowDown", { shiftKey: true });
    press("Enter");
    expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind: "rect", rect: [100, 50, 20, 20], points: [], text: "" });
    expect(screen.getByRole("status").textContent).toBe("Rectangle added.");
  });

  it("REQ-NFR-210 cancels a started shape with Escape and clamps the cursor to the page", () => {
    useStore.setState({ tool: "ellipse" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("Enter");
    for (let i = 0; i < 6; i++) press("ArrowRight", { shiftKey: true });
    expect(useStore.getState().keys).toMatchObject({ x: 200, y: 50 });
    press("Escape");
    expect(screen.getByRole("status").textContent).toBe("Placement cancelled.");
    press("Enter");
    for (let i = 0; i < 5; i++) press("ArrowLeft", { shiftKey: true });
    press("ArrowDown", { shiftKey: true });
    press("ArrowDown", { shiftKey: true });
    press("Enter");
    expect(spies.annotate).toHaveBeenCalledTimes(1);
    expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind: "ellipse", rect: [100, 50, 100, 40], points: [], text: "" });
  });

  it("REQ-NFR-210 draws an ink stroke from the arrow-key path", () => {
    useStore.setState({ tool: "ink" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("Enter");
    press("ArrowRight", { shiftKey: true });
    press("ArrowDown", { shiftKey: true });
    press("Enter");
    expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind: "ink", rect: [100, 50, 20, 20], points: [[100, 50], [120, 50], [120, 70]], text: "" });
  });

  it("REQ-NFR-210 places the selected signature at the virtual cursor", () => {
    const png = btoa(String.fromCharCode(137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 1, 144, 0, 0, 0, 100));
    useStore.setState({ tool: "sign", signatures: [png], signature: 0, signWidth: 150 });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("Enter");
    expect(spies.sign).toHaveBeenCalledWith(1, 0, [25, 31.25, 150, 37.5], 0);
    expect(screen.getByRole("status").textContent).toBe("Signature placed at 100, 50.");
  });

  it("REQ-NFR-210 opens the note text box on Enter and saves the text on Enter", () => {
    useStore.setState({ tool: "note" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("Enter");
    const box = screen.getByRole("textbox");
    fireEvent.change(box, { target: { value: "Check this" } });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind: "note", rect: [100, 50, 24, 24], points: [], text: "Check this" });
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("REQ-NFR-210 draws a line and an arrow from two virtual cursor points", () => {
    for (const kind of ["line", "arrow"] as const) {
      spies.annotate.mockReset();
      useStore.setState({ tool: kind, keys: null });
      const { unmount } = render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
      press("Enter");
      press("ArrowRight", { shiftKey: true });
      press("ArrowDown", { shiftKey: true });
      press("Enter");
      expect(spies.annotate).toHaveBeenCalledWith(1, 0, { kind, rect: [100, 50, 20, 20], points: [[100, 50], [120, 70]], text: "" });
      unmount();
    }
  });

  it("REQ-NFR-210 erases at the virtual cursor", () => {
    useStore.setState({ tool: "eraser" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("ArrowLeft", { shiftKey: true });
    press("Enter");
    expect(spies.erase).toHaveBeenCalledWith(1, 0, 80, 50);
    expect(screen.getByRole("status").textContent).toBe("Erased at 80, 50.");
  });

  it("REQ-NFR-210 marks a text region from two virtual cursor points for each markup tool", () => {
    for (const tool of ["highlight", "underline", "strikeout"] as const) {
      spies.markup.mockReset();
      useStore.setState({ tool, keys: null });
      const { unmount } = render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
      press("Enter");
      press("ArrowRight", { shiftKey: true });
      press("ArrowDown", { shiftKey: true });
      press("Enter");
      expect(spies.markup).toHaveBeenCalledWith(1, 0, [100, 50, 20, 20]);
      unmount();
    }
  });

  it("REQ-NFR-210 marks a redaction area from two virtual cursor points like a rectangle", () => {
    useStore.setState({ tool: "redact" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("Enter");
    press("ArrowRight", { shiftKey: true });
    press("ArrowRight", { shiftKey: true });
    press("ArrowDown", { shiftKey: true });
    press("Enter");
    expect(spies.redact).toHaveBeenCalledWith(1, 0, [100, 50, 40, 20]);
  });

  it("REQ-NFR-210 does not mark a redaction area of two units or less", () => {
    useStore.setState({ tool: "redact" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("Enter");
    press("ArrowRight");
    press("ArrowDown");
    press("Enter");
    expect(spies.redact).not.toHaveBeenCalled();
  });

  it("REQ-NFR-210 applies the style at the virtual cursor", () => {
    useStore.setState({ tool: "style" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("ArrowUp", { shiftKey: true });
    press("Enter");
    expect(spies.style).toHaveBeenCalledWith(1, 0, [100, 30]);
    expect(screen.getByRole("status").textContent).toBe("Style applied at 100, 30.");
  });

  it("REQ-NFR-210 moves the selected annotation with arrows, resizes it with Alt+arrows and deletes it", () => {
    useStore.setState({ tool: "move", annotSel: { doc: 1, page: 0, index: 2, rect: [10, 20, 30, 40] } });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    press("ArrowRight", { shiftKey: true });
    expect(spies.move).toHaveBeenCalledWith(1, 0, [25, 40], [20, 0]);
    expect(useStore.getState().annotSel?.rect).toEqual([30, 20, 30, 40]);
    press("ArrowDown", { altKey: true });
    expect(spies.resize).toHaveBeenCalledWith(1, 0, [45, 40], [0, 2]);
    expect(useStore.getState().annotSel?.rect).toEqual([30, 20, 30, 42]);
    press("Delete");
    expect(spies.remove).toHaveBeenCalledWith(1, 0, 2);
    expect(spies.annotate).not.toHaveBeenCalled();
  });
});

describe("REQ-VIW-315 text selection", () => {
  const text = (el: Element, type: string, x: number, y = 5, init: MouseEventInit = {}) => fireEvent[type as "pointerDown"](el, { clientX: x, clientY: y, pointerId: 1, button: 0, ...init });
  const layer = () => document.querySelector(".textlayer")!;

  it("REQ-VIW-315 a drag over text selects the characters between press and release", async () => {
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 10);
    text(layer(), "pointerMove", 30);
    text(layer(), "pointerUp", 30);
    await vi.waitFor(() => expect(useStore.getState().textSel).toEqual({ doc: 1, anchor: { page: 0, index: 10 }, focus: { page: 0, index: 30 } }));
  });

  it("REQ-VIW-317 a double click selects a word and a triple click selects a line", async () => {
    spies.unit.mockResolvedValue({ doc: 1, anchor: { page: 0, index: 4 }, focus: { page: 0, index: 8 } });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 6, 5, { detail: 2 });
    await vi.waitFor(() => expect(spies.unit).toHaveBeenLastCalledWith(1, { page: 0, index: 6 }, "word"));
    text(layer(), "pointerDown", 6, 5, { detail: 3 });
    await vi.waitFor(() => expect(spies.unit).toHaveBeenLastCalledWith(1, { page: 0, index: 6 }, "line"));
  });

  it("REQ-VIW-315 a click on blank text space clears the selection", async () => {
    useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 1 }, focus: { page: 0, index: 2 } } });
    spies.hit.mockResolvedValueOnce(null);
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 90);
    text(layer(), "pointerUp", 90);
    await vi.waitFor(() => expect(useStore.getState().textSel).toBeNull());
  });

  it("REQ-VIW-310 selecting text opens no menu", async () => {
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 10);
    text(layer(), "pointerMove", 30);
    text(layer(), "pointerUp", 30);
    await vi.waitFor(() => expect(document.querySelectorAll(".textsel").length).toBeGreaterThan(0));
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("REQ-VIW-310 the menu opens on right-click and copies the selected text", async () => {
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 10);
    text(layer(), "pointerMove", 30);
    text(layer(), "pointerUp", 30);
    await vi.waitFor(() => expect(document.querySelectorAll(".textsel").length).toBeGreaterThan(0));
    fireEvent.contextMenu(layer());
    const copy = await screen.findByRole("menuitem", { name: "Copy" });
    fireEvent.click(copy);
    expect(spies.copy).toHaveBeenCalledTimes(1);
  });

  it("REQ-VIW-391 right-click without a selection offers page and zoom actions", async () => {
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    fireEvent.contextMenu(layer());
    for (const name of ["Previous page", "Next page", "Fit page", "Fit width", "Zoom in", "Zoom out", "Actual size (100%)"]) await screen.findByRole("menuitem", { name });
    expect(screen.queryByRole("menuitem", { name: "Copy" })).toBeNull();
    fireEvent.click(screen.getByRole("menuitem", { name: "Actual size (100%)" }));
    expect(useStore.getState().zoom).toBe(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("REQ-VIW-391 right-click on a selection offers select all and the word count above the selection", async () => {
    spies.rects.mockImplementation(async () => [[5, 60, 10, 10]]);
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 10);
    text(layer(), "pointerMove", 30);
    text(layer(), "pointerUp", 30);
    await vi.waitFor(() => expect(document.querySelectorAll(".textsel").length).toBeGreaterThan(0));
    fireEvent.contextMenu(layer());
    await screen.findByRole("menuitem", { name: "Select all" });
    const menu = screen.getByRole("menu");
    await vi.waitFor(() => expect(within(menu).getByRole("status").textContent).toMatch(/^\d+ words$/));
    const first = document.querySelector<HTMLElement>(".textsel")!;
    expect(menu.style.left).toBe(first.style.left);
    expect(menu.style.top).toBe("56px");
    expect(menu.style.transform).toBe("translateY(-100%)");
  });

  it("REQ-ANN-10 a markup tool applies the selection on release and draws no box", async () => {
    useStore.setState({ tool: "highlight" });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    text(layer(), "pointerDown", 10);
    text(layer(), "pointerMove", 30);
    text(layer(), "pointerUp", 30);
    await vi.waitFor(() => expect(spies.markSel).toHaveBeenCalledWith("highlight"));
    expect(spies.markup).not.toHaveBeenCalled();
    expect(document.querySelector(".dragbox")).toBeNull();
  });

  it("REQ-VIW-318 Mod+A selects the page and Escape clears", () => {
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    fireEvent.keyDown(document.querySelector(".page")!, { key: "a", ctrlKey: true });
    expect(spies.selectPage).toHaveBeenCalledWith(1, 0);
    useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 3 } } });
    fireEvent.keyDown(document.querySelector(".page")!, { key: "Escape" });
    expect(useStore.getState().textSel).toBeNull();
  });

  it("REQ-VIW-310 Mod+C copies the selection", () => {
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 3 } } });
    fireEvent.keyDown(document.querySelector(".page")!, { key: "c", ctrlKey: true });
    expect(spies.copy).toHaveBeenCalledTimes(1);
  });

  it("REQ-VIW-316 Shift+arrows move the selection by character and Mod+Shift+arrows by word", () => {
    useStore.setState({ textSel: { doc: 1, anchor: { page: 0, index: 0 }, focus: { page: 0, index: 3 } } });
    render(<Page doc={1} rev={0} page={0} width={200} height={100} />);
    fireEvent.keyDown(document.querySelector(".page")!, { key: "ArrowRight", shiftKey: true });
    expect(spies.moveSel).toHaveBeenLastCalledWith(1, 0, 1, false);
    fireEvent.keyDown(document.querySelector(".page")!, { key: "ArrowLeft", shiftKey: true, ctrlKey: true });
    expect(spies.moveSel).toHaveBeenLastCalledWith(1, 0, -1, true);
  });
});

