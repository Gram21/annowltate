// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { LINK_PREVIEW } from "../model/linkPreview";
import { useStore } from "../state/store";
import { Links } from "./Page";

const { loadTile, loadTextWords } = vi.hoisted(() => ({ loadTile: vi.fn(), loadTextWords: vi.fn() }));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadLinks: vi.fn(async () => [
    { x: 0, y: 0, width: 10, height: 10, target: { kind: "uri", uri: "https://example.org/a" } },
    { x: 0, y: 20, width: 10, height: 10, target: { kind: "page", page: 4, left: 50, top: 128 } },
  ]),
  loadTile,
  loadTextWords,
}));

const line = (y: number, x: number, words: string[]) => words.map((text, i) => ({ text, rect: [x + i * 34, y, 30, 10] }));
/** Entry 13 of a reference list spans y 130 to 168, x 50 to 265; entry 14 starts at y 172. */
const references = [
  ...line(100, 50, ["12.", "Author,", "A.:", "Earlier", "work"]),
  ...line(130, 50, ["13.", "Stacy,", "W.,", "Macmillan,", "J.:", "Cognitive"]),
  ...line(144, 65, ["bias", "in", "software", "engineering.", "Commun.", "ACM"]),
  ...line(158, 65, ["38(6),", "57-63", "(1995)"]),
  ...line(172, 50, ["14.", "Tang,", "A.:", "Software", "designers,", "are"]),
];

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
    zoom: 1,
  });
  loadTextWords.mockReset();
  loadTextWords.mockImplementation(async () => references);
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
  it("opens after the pointer rests on the link, with the destination's entry cropped from the target page", async () => {
    Object.assign(window, { devicePixelRatio: 2 });
    const { internal } = await show();
    fireEvent.pointerEnter(internal);
    await wait(LINK_PREVIEW.delayMs - 1);
    expect(popup()).toBeNull();
    await wait(1);
    expect(popup()).not.toBeNull();
    expect(popup()!.getAttribute("aria-hidden")).toBe("true");
    expect(loadTextWords).toHaveBeenCalledWith(doc, 4);
    // The entry box with 4 pt padding is x 46 to 269 and y 126 to 172: at two device px per point it lies in the first
    // tile row and the first two columns.
    expect(loadTile.mock.calls.map((c) => [c[0], c[1], c[2], c[3], c[4], c[5]])).toEqual([
      [doc, 0, 4, 2, 0, 0],
      [doc, 0, 4, 2, 1, 0],
    ]);
    expect(putImageData).toHaveBeenCalledWith({ width: 512, height: 512 }, -92, -252);
    const canvas = popup()!.querySelector("canvas")!;
    expect([canvas.width, canvas.height]).toEqual([446, 92]);
    expect([canvas.style.width, canvas.style.height]).toEqual(["223px", "46px"]);
  });

  it("falls back to a page-wide window from the destination when the page has no entry there", async () => {
    loadTextWords.mockImplementation(async () => []);
    const { internal } = await show();
    await open(internal);
    const canvas = popup()!.querySelector("canvas")!;
    // From 6 pt left of the destination to the right page edge, 551 pt wide, at the cap's 560 : 240.
    expect(canvas.style.width).toBe("551px");
    expect(canvas.style.height).toBe(`${Math.round((551 * 240) / 560)}px`);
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
    expect(jumpTo).toHaveBeenCalledWith(4, 128);
  });

  it("reuses the page words and the rendered crop, and fetches both again after the document revision changes", async () => {
    const { internal, view } = await show(0);
    await open(internal);
    expect(loadTile).toHaveBeenCalledTimes(1);
    expect(loadTextWords).toHaveBeenCalledTimes(1);
    fireEvent.pointerLeave(internal);
    await open(internal);
    expect(popup()).not.toBeNull();
    expect(loadTile).toHaveBeenCalledTimes(1);
    expect(loadTextWords).toHaveBeenCalledTimes(1);
    fireEvent.pointerLeave(internal);
    view.rerender(<Links doc={doc} rev={1} page={0} zoom={1} />);
    await act(async () => {});
    await open(screen.getAllByRole("link")[1]!);
    expect(popup()).not.toBeNull();
    expect(loadTile).toHaveBeenCalledTimes(2);
    expect(loadTile.mock.calls[1]![1]).toBe(1);
    expect(loadTextWords).toHaveBeenCalledTimes(2);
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
