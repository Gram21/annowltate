// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useStore } from "../state/store";
import type { FormField } from "../state/store";
import { Fields } from "./Page";

const field = (id: number, name: string, top: number): FormField => ({ id, kind: "text", name, value: "", checked: false, multiline: false, rect: [10, top, 100, 20], options: [] });
const fields = [field(1, "a", 10), field(2, "b", 40), field(3, "c", 70)];

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadFields: vi.fn(async () => [...fields]),
  setField: vi.fn(),
}));

describe("Fields", () => {
  it("REQ-FRM-40 moves the focus to the next field on Tab and back on Shift+Tab", async () => {
    useStore.setState({ ribbon: "forms" });
    await act(async () => void render(<Fields doc={1} rev={0} page={0} zoom={1} />));
    screen.getByLabelText("a").focus();
    fireEvent.keyDown(screen.getByLabelText("a"), { key: "Tab" });
    expect(document.activeElement).toBe(screen.getByLabelText("b"));
    fireEvent.keyDown(screen.getByLabelText("b"), { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(screen.getByLabelText("a"));
  });

  it("REQ-FRM-40 keeps the focus on the next field after a changed value reloads the fields", async () => {
    useStore.setState({ ribbon: "forms" });
    let view!: ReturnType<typeof render>;
    await act(async () => void (view = render(<Fields doc={1} rev={0} page={0} zoom={1} />)));
    const a = screen.getByLabelText("a") as HTMLInputElement;
    a.focus();
    a.value = "x";
    fireEvent.keyDown(a, { key: "Tab" });
    await act(async () => view.rerender(<Fields doc={1} rev={1} page={0} zoom={1} />));
    expect(document.activeElement).toBe(screen.getByLabelText("b"));
  });
});
