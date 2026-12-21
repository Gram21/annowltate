// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { LINK_PREVIEW } from "../model/linkPreview";
import { useStore } from "../state/store";
import { Links } from "./Page";

const { loadTile } = vi.hoisted(() => ({ loadTile: vi.fn() }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadLinks: vi.fn(async () => [
    { x: 0, y: 0, width: 10, height: 10, target: { kind: "uri", uri: "https://example.org/a" } },
    { x: 0, y: 20, width: 10, height: 10, target: { kind: "page", page: 4, top: 300 } },
  ]),
  loadTile,
}));

const page = { width: 595, height: 842 };
const putImageData = vi.fn();
const jumpTo = vi.fn();
let nextDoc = 100;
let doc = 0;

async function show(rev = 0) {
  const view = render(<Links doc={doc} rev={rev} page={0} zoom={1} />);
  await act(async () => {});
  const [web, internal] = screen.getAllByRole("link");
  return { web: web!, internal: internal!, view };
}

const wait = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));
const popup = () => screen.queryByTestId("link-preview");

async function open(link: HTMLElement) {
  fireEvent.pointerEnter(link);
  await wait(LINK_PREVIEW.delayMs);
}

beforeEach(() => {
  vi.useFakeTimers();
  doc = nextDoc++;
  useStore.setState({
    docs: { [doc]: { id: doc, rev: 0, title: "t", pages: Array.from({ length: 6 }, () => page), labels: ["i", "ii", "1", "2", "3", "4"] } },
    jumpTo,
    locale: "en",
  });
  loadTile.mockReset();
  loadTile.mockImplementation(async () => ({ width: 512, height: 512 }));
  putImageData.mockReset();
  jumpTo.mockReset();
  HTMLCanvasElement.prototype.getContext = vi.fn(() => ({ putImageData })) as unknown as HTMLCanvasElement["getContext"];
  Object.assign(window, { innerWidth: 1600, innerHeight: 1000, devicePixelRatio: 1 });
});

afterEach(() => {
  vi.useRealTimers();
});

describe("REQ-VIW-285 internal link preview", () => {
  it("opens after the pointer rests on the link, with the band of the target page and its label", async () => {
    Object.assign(window, { devicePixelRatio: 2 });
    const { internal } = await show();
    fireEvent.pointerEnter(internal);
    await wait(LINK_PREVIEW.delayMs - 1);
    expect(popup()).toBeNull();
    await wait(1);
    expect(popup()).not.toBeNull();
    expect(popup()!.getAttribute("aria-hidden")).toBe("true");
    expect(popup()!.textContent).toBe("p. 3");
    expect(popup()!.querySelector("canvas")).not.toBeNull();
    expect(popup()!.querySelector(".link-preview-marker")).not.toBeNull();
    // At two device px per CSS px the band is 800 x 600 device px and, 300 pt down, crosses the first two rows and columns.
    expect(loadTile.mock.calls.map((c) => [c[0], c[1], c[2], c[4], c[5]])).toEqual([
      [doc, 0, 4, 0, 0],
      [doc, 0, 4, 1, 0],
      [doc, 0, 4, 0, 1],
      [doc, 0, 4, 1, 1],
    ]);
    expect(putImageData).toHaveBeenCalledTimes(4);
    expect(popup()!.querySelector("canvas")!.width).toBeCloseTo(800, -1);
  });

  it("leaves a web link with its native tooltip and no preview", async () => {
    const { web, internal } = await show();
    expect(web.getAttribute("title")).toBe("https://example.org/a");
    expect(internal.getAttribute("title")).toBeNull();
    expect(internal.getAttribute("aria-label")).toMatch(/5$/);
    await open(web);
    await wait(1000);
    expect(popup()).toBeNull();
    expect(loadTile).not.toHaveBeenCalled();
  });

  it("closes on Escape and stays closed until the pointer leaves the link", async () => {
    const { internal } = await show();
    await open(internal);
    expect(popup()).not.toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(popup()).toBeNull();
    await wait(1000);
    expect(popup()).toBeNull();
    fireEvent.pointerLeave(internal);
    await open(internal);
    expect(popup()).not.toBeNull();
  });

  it("does not open when Escape comes before the delay ends", async () => {
    const { internal } = await show();
    fireEvent.pointerEnter(internal);
    await wait(50);
    fireEvent.keyDown(window, { key: "Escape" });
    await wait(1000);
    expect(popup()).toBeNull();
  });

  it.each([
    ["scrolling", () => fireEvent.scroll(window)],
    ["the wheel", () => fireEvent.wheel(window)],
    ["a click", () => fireEvent.pointerDown(document.body)],
    ["the window losing focus", () => fireEvent.blur(window)],
  ])("closes on %s", async (_, close) => {
    const { internal } = await show();
    await open(internal);
    expect(popup()).not.toBeNull();
    close();
    expect(popup()).toBeNull();
  });

  it("closes when the pointer leaves the link and does not open after a short pass", async () => {
    const { internal } = await show();
    await open(internal);
    fireEvent.pointerLeave(internal);
    expect(popup()).toBeNull();
    fireEvent.pointerEnter(internal);
    await wait(100);
    fireEvent.pointerLeave(internal);
    await wait(1000);
    expect(popup()).toBeNull();
  });

  it("REQ-VIW-250 keeps the link clickable and jumps to the destination's position", async () => {
    const { internal } = await show();
    await open(internal);
    fireEvent.click(internal);
    expect(jumpTo).toHaveBeenCalledWith(4, 300);
  });

  it("reuses a rendered band and renders it again after the document revision changes", async () => {
    const { internal, view } = await show(0);
    await open(internal);
    expect(loadTile).toHaveBeenCalledTimes(1);
    fireEvent.pointerLeave(internal);
    await open(internal);
    expect(popup()).not.toBeNull();
    expect(loadTile).toHaveBeenCalledTimes(1);
    fireEvent.pointerLeave(internal);
    view.rerender(<Links doc={doc} rev={1} page={0} zoom={1} />);
    await act(async () => {});
    await open(screen.getAllByRole("link")[1]!);
    expect(popup()).not.toBeNull();
    expect(loadTile).toHaveBeenCalledTimes(2);
    expect(loadTile.mock.calls[1]![1]).toBe(1);
  });

  it("shows nothing and keeps nothing when a tile is gone, as for a stale revision", async () => {
    loadTile.mockImplementation(async () => null);
    const { internal } = await show();
    await open(internal);
    expect(popup()).toBeNull();
    fireEvent.pointerLeave(internal);
    loadTile.mockImplementation(async () => ({ width: 512, height: 512 }));
    await open(internal);
    expect(popup()).not.toBeNull();
  });
});
