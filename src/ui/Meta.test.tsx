// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";

const ipc = vi.hoisted(() => ({ docSetMetadata: vi.fn(() => Promise.resolve()) }));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

import { useStore } from "../state/store";
import { Meta } from "./Meta";

const initial = useStore.getState();

beforeEach(() => {
  ipc.docSetMetadata.mockClear();
  useStore.setState(initial, true);
  act(() => useStore.setState({ active: 3, meta: ["T", "A", "S", "K"] }));
  render(<Meta />);
});

describe("Meta", () => {
  it("REQ-MET-40 edits title, author, subject and keywords and saves them", () => {
    const fields = screen.getAllByRole("textbox").filter((f) => !(f as HTMLInputElement).readOnly);
    expect(fields).toHaveLength(4);
    fireEvent.change(fields[0]!, { target: { value: "New title" } });
    fireEvent.change(fields[3]!, { target: { value: "a, b" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(ipc.docSetMetadata).toHaveBeenCalledWith(3, ["New title", "A", "S", "a, b"]);
  });

  it("REQ-MET-10 REQ-MET-20 shows creator, producer, dates and document properties read-only", () => {
    act(() =>
      useStore.setState({
        meta: ["T", "A", "S", "K", "Writer", "Engine", "D:2020", "D:2024"],
        props: { version: "1.7", pages: 12, firstPageSize: [595, 842], fileSize: 4096, encrypted: true, tagged: false, pdfa: "2B", conflicts: [] },
      }),
    );
    for (const v of ["Writer", "Engine", "D:2020", "D:2024"]) {
      expect((screen.getByDisplayValue(v) as HTMLInputElement).readOnly).toBe(true);
    }
    for (const v of ["1.7", "12", "595 x 842", "4,096", "PDF/A-2B"]) expect(screen.getByText(v)).toBeTruthy();
  });

  it("REQ-MET-30 shows the XMP value next to the Info value when they differ", () => {
    act(() =>
      useStore.setState({
        props: { version: "1.7", pages: 1, firstPageSize: null, fileSize: 1, encrypted: false, tagged: true, pdfa: "", conflicts: [{ field: "title", info: "T", xmp: "X" }] },
      }),
    );
    expect(screen.getByText("X")).toBeTruthy();
    expect(screen.getByText("Title (XMP)")).toBeTruthy();
    expect(screen.getByDisplayValue("T")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(ipc.docSetMetadata).toHaveBeenCalledWith(3, ["T", "A", "S", "K"]);
  });
});
