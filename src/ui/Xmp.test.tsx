// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";

const ipc = vi.hoisted(() => ({ docXmp: vi.fn(() => Promise.resolve("<x:xmpmeta/>")) }));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

import { run, useStore } from "../state/store";
import { Xmp } from "./Xmp";

const initial = useStore.getState();

beforeEach(() => {
  ipc.docXmp.mockClear();
  useStore.setState(initial, true);
});

describe("Xmp", () => {
  it("REQ-MET-70 runs doc.showXmp and shows the packet as read-only text", async () => {
    act(() => useStore.setState({ active: 3 }));
    run("doc.showXmp");
    await waitFor(() => expect(useStore.getState().xmp).toBe("<x:xmpmeta/>"));
    expect(ipc.docXmp).toHaveBeenCalledWith(3);
    render(<Xmp />);
    const box = screen.getByRole("textbox") as HTMLTextAreaElement;
    expect(box.readOnly).toBe(true);
    expect(box.value).toBe("<x:xmpmeta/>");
  });

  it("REQ-MET-70 shows None for a document without an XMP packet", () => {
    act(() => useStore.setState({ xmp: "" }));
    render(<Xmp />);
    expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe("None");
  });

  it("REQ-MET-70 closes on the close button and on Escape", () => {
    act(() => useStore.setState({ xmp: "<x:xmpmeta/>" }));
    render(<Xmp />);
    fireEvent.click(screen.getAllByRole("button", { name: "Close" })[0]!);
    expect(useStore.getState().xmp).toBeNull();
    act(() => useStore.setState({ xmp: "<x:xmpmeta/>" }));
    fireEvent.keyDown(document, { key: "Escape" });
    expect(useStore.getState().xmp).toBeNull();
  });
});
