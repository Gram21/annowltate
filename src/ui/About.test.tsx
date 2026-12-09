// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import pkg from "../../package.json";

const ipc = vi.hoisted(() => ({ openUri: vi.fn(() => Promise.resolve()) }));
vi.mock("../platform/ipc", async (orig) => ({ ...(await orig<object>()), ...ipc }));

import { run, useStore } from "../state/store";
import { About } from "./About";

const initial = useStore.getState();

beforeEach(() => {
  ipc.openUri.mockClear();
  useStore.setState(initial, true);
  render(<About />);
});

describe("About", () => {
  it("REQ-PLT-130 help.about shows version and license", () => {
    expect(screen.queryByRole("dialog")).toBeNull();
    act(() => run("help.about"));
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.getByText(new RegExp(pkg.version.replace(/\./g, "\\.")))).toBeTruthy();
    expect(screen.getByText(/GPL-3\.0-only/)).toBeTruthy();
  });

  it("REQ-PLT-130 shows the logo, opens the source repository and lists bundled notices", async () => {
    act(() => run("help.about"));
    expect(screen.getByRole("dialog").querySelector("img")?.getAttribute("src")).toBe("/logo-mark.svg");
    fireEvent.click(screen.getByRole("button", { name: pkg.repository }));
    expect(ipc.openUri).toHaveBeenCalledWith(pkg.repository, expect.any(String), expect.any(Array));
    expect(screen.getByText("Third-party notices")).toBeTruthy();
    expect(await screen.findByText(/Tesseract OCR \(macOS\) 5\.5\.5 · Apache-2\.0/)).toBeTruthy();
    expect(screen.getByText(/PDFium chromium\/8179 · BSD-3-Clause/)).toBeTruthy();
    expect(screen.getByText(/^react 19\.3\.1 · MIT$/)).toBeTruthy();
  });
});
