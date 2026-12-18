// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { TEXT_END } from "../model/textsel";
import { Page } from "./Page";

const ipc = vi.hoisted(() => ({ docTextSpan: vi.fn() }));
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<object>()), docTextSpan: ipc.docTextSpan }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadTile: vi.fn(async () => null),
  loadLinks: vi.fn(async () => []),
  loadFields: vi.fn(async () => []),
  loadTextRects: vi.fn(async () => []),
}));

beforeEach(() => {
  ipc.docTextSpan.mockReset();
  vi.stubGlobal("IntersectionObserver", class { observe() {} disconnect() {} });
});

describe("Page text alternative", () => {
  it("REQ-NFR-310 exposes the full text of the page to assistive technology", async () => {
    ipc.docTextSpan.mockResolvedValue({ text: "Quarterly report\nRevenue rose", rects: [], count: 28 });
    const { container } = render(<Page doc={7} rev={0} page={2} width={100} height={100} />);
    expect(await screen.findByText("Quarterly report Revenue rose")).toBeTruthy();
    expect(ipc.docTextSpan).toHaveBeenCalledWith(7, 2, 0, TEXT_END);
    expect(container.querySelector(".page .sr-only")?.textContent).toBe("Quarterly report\nRevenue rose");
  });

  it("REQ-NFR-310 adds no text alternative for a page without text", async () => {
    ipc.docTextSpan.mockResolvedValue({ text: "", rects: [], count: 0 });
    const { container } = render(<Page doc={7} rev={0} page={0} width={100} height={100} />);
    await vi.waitFor(() => expect(ipc.docTextSpan).toHaveBeenCalled());
    expect(container.querySelector(".sr-only")).toBeNull();
  });

  it("REQ-NFR-310 adds no text alternative when the text cannot be read", async () => {
    ipc.docTextSpan.mockRejectedValue(new Error("unknown page"));
    const { container } = render(<Page doc={7} rev={0} page={0} width={100} height={100} />);
    await vi.waitFor(() => expect(ipc.docTextSpan).toHaveBeenCalled());
    expect(container.querySelector(".sr-only")).toBeNull();
  });

  it("REQ-NFR-310 reads one page at a time and skips pages that unmounted", async () => {
    const release: Array<() => void> = [];
    ipc.docTextSpan.mockImplementation(() => new Promise((resolve) => release.push(() => resolve({ text: "t", rects: [], count: 1 }))));
    const first = render(<Page doc={7} rev={0} page={0} width={100} height={100} />);
    const second = render(<Page doc={7} rev={0} page={1} width={100} height={100} />);
    const third = render(<Page doc={7} rev={0} page={2} width={100} height={100} />);
    await vi.waitFor(() => expect(ipc.docTextSpan).toHaveBeenCalledTimes(1));
    second.unmount();
    release[0]!();
    await vi.waitFor(() => expect(ipc.docTextSpan).toHaveBeenCalledTimes(2));
    expect(ipc.docTextSpan).toHaveBeenLastCalledWith(7, 2, 0, TEXT_END);
    release[1]!();
    first.unmount();
    third.unmount();
  });
});
