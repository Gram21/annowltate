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
    const fields = screen.getAllByRole("textbox");
    expect(fields).toHaveLength(4);
    fireEvent.change(fields[0]!, { target: { value: "New title" } });
    fireEvent.change(fields[3]!, { target: { value: "a, b" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(ipc.docSetMetadata).toHaveBeenCalledWith(3, ["New title", "A", "S", "a, b"]);
  });
});
