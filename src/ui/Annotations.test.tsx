// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { AnnotationItem } from "../model/doc";
import { translate } from "../model/i18n";

const ipc = vi.hoisted(() => ({
  docAnnotations: vi.fn(),
  docAnnotationReply: vi.fn(() => Promise.resolve()),
  docAnnotationDelete: vi.fn(() => Promise.resolve()),
}));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

import { Annotations } from "./Annotations";

const note: AnnotationItem = {
  page: 0,
  index: 2,
  kind: "Text",
  contents: "first",
  author: "Ada",
  editable: false,
  rect: [0, 0, 10, 10],
  color: null,
  covered: "",
};
const t = (k: Parameters<typeof translate>[1]) => translate("en", k);

beforeEach(() => {
  ipc.docAnnotationReply.mockClear();
  ipc.docAnnotations.mockResolvedValue([note]);
});

describe("REQ-NFR-210 annotation list keyboard", () => {
  const second: AnnotationItem = { ...note, page: 1, index: 5, contents: "second" };
  it("moves focus between entries with the arrow keys and deletes the focused entry with Delete", async () => {
    ipc.docAnnotations.mockResolvedValue([note, second]);
    ipc.docAnnotationDelete.mockClear();
    const { container } = render(<Annotations doc={7} rev={0} t={t} />);
    await screen.findByText("first");
    const [first, next] = container.querySelectorAll<HTMLButtonElement>(".annot-jump");
    first!.focus();
    fireEvent.keyDown(first!, { key: "ArrowDown" });
    expect(document.activeElement).toBe(next);
    fireEvent.keyDown(next!, { key: "ArrowDown" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first!, { key: "Delete" });
    expect(ipc.docAnnotationDelete).toHaveBeenCalledWith(7, 0, 2);
  });
});

describe("Annotations reply form", () => {
  it("REQ-ANN-240 sends the reply to the parent annotation and clears the field", async () => {
    render(<Annotations doc={7} rev={0} t={t} />);
    const input = (await screen.findByRole("textbox", { name: "Reply" })) as HTMLInputElement;
    fireEvent.change(input, { target: { value: "agreed" } });
    fireEvent.click(screen.getByRole("button", { name: "Send reply" }));
    expect(ipc.docAnnotationReply).toHaveBeenCalledWith(7, 0, 2, "agreed");
    expect(input.value).toBe("");
  });

  it("REQ-ANN-240 ignores a blank reply", async () => {
    render(<Annotations doc={7} rev={0} t={t} />);
    const input = await screen.findByRole("textbox", { name: "Reply" });
    fireEvent.change(input, { target: { value: "   " } });
    fireEvent.click(screen.getByRole("button", { name: "Send reply" }));
    expect(ipc.docAnnotationReply).not.toHaveBeenCalled();
  });
});
