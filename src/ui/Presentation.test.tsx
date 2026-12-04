// @vitest-environment jsdom
import { beforeEach, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useStore } from "../state/store";
import { Presentation } from "./Presentation";

vi.mock("../platform/display", () => ({
  isFullscreen: () => Promise.resolve(false),
  setFullscreen: () => Promise.resolve(),
  keepDisplayAwake: () => Promise.resolve(),
}));

const initial = useStore.getState();
const pages = Array.from({ length: 5 }, () => ({ width: 612, height: 792 }));

beforeEach(() => {
  useStore.setState({ ...initial, locale: "en", active: 1, docs: { 1: { id: 1, pages } } as never, current: 1, mode: "single", presentation: { doc: 1, mode: "continuous", returnMode: "continuous", zoom: 1, current: 1, fullscreen: false } }, true);
});

it("REQ-VIW-215 arrow keys change the page and REQ-VIW-214 announce the page", () => {
  render(<Presentation />);
  fireEvent.keyDown(window, { key: "ArrowRight" });
  expect(useStore.getState().current).toBe(2);
  expect(screen.getByRole("status").textContent).toBe("Page 3 of 5");
});

it("REQ-VIW-216 digits and Enter go to a page", () => {
  render(<Presentation />);
  fireEvent.keyDown(window, { key: "4" });
  fireEvent.keyDown(window, { key: "Enter" });
  expect(useStore.getState().current).toBe(3);
});

it("REQ-VIW-218 B shows a black screen that a click removes", () => {
  const { container } = render(<Presentation />);
  fireEvent.keyDown(window, { key: "b" });
  expect(container.querySelector('[data-blank="black"]')).not.toBeNull();
  act(() => {
    fireEvent.click(window);
  });
  expect(container.querySelector(".presentation-blank")).toBeNull();
  expect(useStore.getState().current).toBe(1);
});

it("REQ-VIW-212 Escape leaves presentation mode", () => {
  render(<Presentation />);
  fireEvent.keyDown(window, { key: "Escape" });
  expect(useStore.getState().presentation).toBeNull();
});
