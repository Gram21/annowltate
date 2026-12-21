// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import { useStore } from "../state/store";
import { Drag, Notes } from "./Page";

const annotate = vi.hoisted(() => vi.fn());
const ipc = vi.hoisted(() => ({ docAnnotations: vi.fn(), docAnnotationMove: vi.fn(async () => undefined), docAnnotationResize: vi.fn(async () => undefined) }));

vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  annotate,
}));

describe("sticky note", () => {
  it("REQ-ANN-80 opens the comment box at the click point and creates the note with its text", () => {
    act(() => useStore.setState({ tool: "note" }));
    const view = render(<Drag doc={1} page={2} zoom={2} />);
    const layer = view.container.querySelector(".drag") as HTMLElement;
    layer.setPointerCapture = vi.fn();
    fireEvent.pointerDown(layer, { clientX: 40, clientY: 60 });
    fireEvent.pointerUp(layer, { clientX: 40, clientY: 60 });
    const box = view.container.querySelector("textarea") as HTMLTextAreaElement;
    expect(box).toBeTruthy();
    fireEvent.change(box, { target: { value: "remember" } });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(annotate).toHaveBeenCalledWith(1, 2, { kind: "note", rect: [20, 30, 24, 24], points: [], text: "remember" });
  });
});

describe("sticky note editing", () => {
  const item = { page: 2, index: 5, kind: "Text", contents: "old", author: "", editable: true, rect: [20, 30, 24, 24] as [number, number, number, number], color: null, covered: "" };
  const setup = async () => {
    ipc.docAnnotations.mockResolvedValue([item, { ...item, index: 6, kind: "Highlight" }]);
    const { docAnnotationMove: move, docAnnotationResize: resize } = ipc;
    move.mockClear();
    resize.mockClear();
    act(() => useStore.setState({ tool: null, markComment: null }));
    const view = render(<Notes doc={1} rev={0} page={2} zoom={2} width={600} height={800} />);
    const note = (await view.findByRole("button", { name: /old/ })) as HTMLElement;
    note.setPointerCapture = vi.fn();
    return { note, move, resize, grip: note.querySelector(".notegrip") as HTMLElement };
  };

  it("REQ-ANN-85 opens the note text for editing on click", async () => {
    const { note } = await setup();
    fireEvent.pointerDown(note, { clientX: 50, clientY: 50 });
    fireEvent.pointerUp(note, { clientX: 50, clientY: 50 });
    expect(useStore.getState().markComment).toMatchObject({ index: 5, contents: "old" });
  });

  it("REQ-ANN-90 moves the note by the drag distance in page points", async () => {
    const { note, move } = await setup();
    fireEvent.pointerDown(note, { clientX: 50, clientY: 50 });
    fireEvent.pointerMove(note, { clientX: 90, clientY: 70 });
    fireEvent.pointerUp(note, { clientX: 90, clientY: 70 });
    expect(move).toHaveBeenCalledWith(1, 2, [32, 42], [20, 10]);
    expect(useStore.getState().markComment).toBeNull();
  });

  it("REQ-ANN-90 moves at a point of the note that no later annotation covers", async () => {
    ipc.docAnnotations.mockResolvedValue([item, { ...item, index: 6, kind: "Square", rect: [20, 30, 12, 12] }]);
    const view = render(<Notes doc={1} rev={0} page={2} zoom={2} width={600} height={800} />);
    const note = (await view.findAllByRole("button", { name: /old/ }))[0] as HTMLElement;
    note.setPointerCapture = vi.fn();
    ipc.docAnnotationMove.mockClear();
    fireEvent.pointerDown(note, { clientX: 50, clientY: 50 });
    fireEvent.pointerMove(note, { clientX: 70, clientY: 50 });
    fireEvent.pointerUp(note, { clientX: 70, clientY: 50 });
    expect(ipc.docAnnotationMove).toHaveBeenCalledWith(1, 2, [38, 36], [10, 0]);
  });

  it("REQ-ANN-95 resizes the note from its corner grip", async () => {
    const { note, grip, resize } = await setup();
    note.setPointerCapture = grip.setPointerCapture = vi.fn();
    fireEvent.pointerDown(grip, { clientX: 100, clientY: 100 });
    fireEvent.pointerMove(grip, { clientX: 120, clientY: 140 });
    fireEvent.pointerUp(grip, { clientX: 120, clientY: 140 });
    expect(resize).toHaveBeenCalledWith(1, 2, [32, 42], [10, 20]);
  });
});
