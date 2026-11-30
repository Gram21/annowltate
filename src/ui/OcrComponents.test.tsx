// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { OcrStatus } from "../model/ocrComponents";
import { useStore } from "../state/store";
import { translate } from "../model/i18n";
import { OcrComponents } from "./OcrComponents";

const ipc = vi.hoisted(() => ({
  componentsStatus: vi.fn(() => Promise.resolve(null)),
  componentsInstall: vi.fn(() => Promise.resolve()),
  componentsRemove: vi.fn(() => Promise.resolve()),
  componentsCancel: vi.fn(() => Promise.resolve()),
}));
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });
});
vi.mock("../platform/ipc", async (importOriginal) => ({ ...(await importOriginal<typeof import("../platform/ipc")>()), ...ipc }));

const status: OcrStatus = {
  engine: { id: "tesseract", version: "5.5.5", licence: "Apache-2.0", size: 9_000_000, available: true, installed: false },
  languages: [
    { id: "eng", version: "c", licence: "Apache-2.0", size: 4_000_000, available: true, installed: true },
    { id: "deu", version: "c", licence: "Apache-2.0", size: 1_500_000, available: true, installed: false },
    { id: "hin", version: "c", licence: "Apache-2.0", size: 1_100_000, available: false, installed: false },
  ],
};

const open = (extra = {}) => useStore.setState({ componentsOpen: true, components: status, componentsJob: null, componentsError: null, componentsNotice: null, ...extra });

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ locale: "en", componentsOpen: false });
});

describe("OCR components dialog", () => {
  it("REQ-OCR-110 is absent while closed", () => {
    render(<OcrComponents />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("REQ-OCR-110 lists each component with its size and licence", () => {
    open();
    render(<OcrComponents />);
    expect(screen.getByRole("dialog", { name: "OCR components" }).querySelectorAll("tbody tr")).toHaveLength(4);
    expect(screen.getByRole("columnheader", { name: "Size" })).toBeTruthy();
    expect(screen.getAllByText("Apache-2.0")).toHaveLength(4);
    expect(screen.getByText("Not available on this platform")).toBeTruthy();
  });

  it("REQ-OCR-110 shows the total download size before the download starts", () => {
    open();
    render(<OcrComponents />);
    fireEvent.click(screen.getByRole("button", { name: "Install selected" }));
    expect(screen.getByRole("group", { name: "Confirm download" }).textContent).toContain("Download 10.5 MB now?");
    expect(ipc.componentsInstall).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Download" }));
    expect(ipc.componentsInstall).toHaveBeenCalledWith(["tesseract", "deu"]);
  });

  it("REQ-OCR-110 shows progress with a progress bar and a cancel button", () => {
    open({ componentsJob: { ids: ["deu"], id: "deu", done: 50, total: 100 } });
    render(<OcrComponents />);
    const live = screen.getByRole("status");
    expect(live.textContent).toContain("Downloading deu");
    const bar = screen.getByRole("progressbar", { name: "Download progress" });
    expect(bar.getAttribute("value")).toBe("50");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(ipc.componentsCancel).toHaveBeenCalledTimes(1);
  });

  it("REQ-OCR-130 removes an installed component through its own button", () => {
    open();
    render(<OcrComponents />);
    fireEvent.click(screen.getByRole("button", { name: "Remove eng" }));
    expect(ipc.componentsRemove).toHaveBeenCalledWith(["eng"]);
  });

  it("REQ-OCR-140 shows the reason it opened as an alert", () => {
    open({ componentsNotice: "ocr.not_installed" });
    render(<OcrComponents />);
    expect(screen.getByRole("alert").textContent).toContain("The OCR engine is not installed");
  });

  it("REQ-OCR-120 shows a verification failure as an alert", () => {
    open({ componentsError: "component.hash_mismatch" });
    render(<OcrComponents />);
    expect(screen.getByRole("alert").textContent).toContain("checksum");
  });

  it("REQ-OCR-110 Escape closes the dialog", () => {
    open();
    render(<OcrComponents />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(useStore.getState().componentsOpen).toBe(false);
  });

  it("REQ-OCR-110 shows language display names and the code in a tooltip", async () => {
    open();
    render(<OcrComponents />);
    expect(screen.getByText("German")).toBeTruthy();
    fireEvent.pointerEnter(screen.getByText("German"));
    expect((await screen.findByRole("tooltip")).textContent).toBe("deu");
  });
  it("REQ-NFR-360 explains why the install button is disabled", async () => {
    open({ components: { ...status, languages: status.languages.map((l) => ({ ...l, installed: true })) } });
    render(<OcrComponents />);
    fireEvent.pointerEnter(screen.getByRole("button", { name: "Install selected" }));
    expect((await screen.findByRole("tooltip")).textContent).toBe("Select a component to install.");
  });
});
