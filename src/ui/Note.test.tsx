// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import { useStore } from "../state/store";
import { Drag } from "./Page";

const annotate = vi.hoisted(() => vi.fn());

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
