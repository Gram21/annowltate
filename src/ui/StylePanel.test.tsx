// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { styleColors } from "../model/markup";
import { useStore } from "../state/store";
import { StylePanel } from "./StylePanel";

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();
const strokeSwatches = () => screen.getAllByRole("button", { name: new RegExp(`^${t("style.color")} \\d`) });
const fillSwatches = () => screen.getAllByRole("button", { name: new RegExp(`^${t("style.fill")} \\d`) });

beforeEach(() => {
  useStore.setState(initial, true);
  act(() => {
    useStore.setState({ style: { ...initial.style, rgb: null, fill: null } });
  });
  render(<StylePanel />);
});

describe("StylePanel", () => {
  it("REQ-ANN-40 gives every swatch a distinct accessible name", () => {
    const names = [...strokeSwatches(), ...fillSwatches()].map((b) => b.getAttribute("aria-label"));
    expect(new Set(names).size).toBe(styleColors.length * 2);
  });

  it("REQ-ANN-40 offers at least six stroke and six fill swatches", () => {
    expect(strokeSwatches().length).toBeGreaterThanOrEqual(6);
    expect(fillSwatches().length).toBe(strokeSwatches().length);
  });

  it("selects a stroke color and marks its swatch pressed", () => {
    fireEvent.click(strokeSwatches()[1]!);

    expect(useStore.getState().style.rgb).toEqual(styleColors[1]);
    expect(strokeSwatches()[1]!.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("button", { name: t("style.default") }).getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(screen.getByRole("button", { name: t("style.default") }));
    expect(useStore.getState().style.rgb).toBeNull();
  });

  it("selects a fill color and clears it with No fill", () => {
    fireEvent.click(fillSwatches()[2]!);
    expect(useStore.getState().style.fill).toEqual(styleColors[2]);

    fireEvent.click(screen.getByRole("button", { name: t("style.noFill") }));
    expect(useStore.getState().style.fill).toBeNull();
  });

  it("REQ-NFR-230 gives the width and opacity controls accessible names and updates the style", () => {
    const width = screen.getByRole("combobox", { name: new RegExp(t("style.width")) });
    fireEvent.change(width, { target: { value: "4" } });
    expect(useStore.getState().style.width).toBe(4);

    const opacity = screen.getByRole("slider", { name: t("style.opacity") });
    fireEvent.change(opacity, { target: { value: "50" } });
    expect(useStore.getState().style.opacity).toBe(0.5);
  });

  it("REQ-ANN-60 adds a custom RGB color to both palettes and selects it", () => {
    fireEvent.change(screen.getByLabelText(t("style.custom")), { target: { value: "#0a0b0c" } });
    fireEvent.click(screen.getByRole("button", { name: t("style.addColor") }));
    expect(useStore.getState().style.rgb).toEqual([10, 11, 12]);
    expect(useStore.getState().customColors).toEqual([[10, 11, 12]]);
    expect(strokeSwatches().length).toBe(styleColors.length + 1);
    expect(fillSwatches().length).toBe(styleColors.length + 1);
  });

  it("REQ-FRM-100 sets and clears the free text border color", () => {
    const swatches = screen.getAllByRole("button", { name: new RegExp(`^${t("style.border")} \\d`) });
    fireEvent.click(swatches[1]!);
    expect(useStore.getState().style.border).toEqual(styleColors[1]);
    fireEvent.click(screen.getByRole("button", { name: t("style.noBorder") }));
    expect(useStore.getState().style.border).toBeNull();
  });

  it("REQ-FRM-100 sets and clears the free text font size", () => {
    const size = screen.getByLabelText(t("style.fontSize"));
    fireEvent.change(size, { target: { value: "18" } });
    expect(useStore.getState().style.fontSize).toBe(18);
    fireEvent.change(size, { target: { value: "" } });
    expect(useStore.getState().style.fontSize).toBeUndefined();
  });
});
