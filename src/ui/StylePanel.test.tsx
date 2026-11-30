// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { translate } from "../model/i18n";
import { styleColors } from "../model/markup";
import { useStore } from "../state/store";
import { StylePanel } from "./StylePanel";

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();
const swatches = (scope: HTMLElement, label: Parameters<typeof translate>[1]) => within(scope).queryAllByRole("button", { name: new RegExp(`^${t(label)} \\d`) });
const panel = () => screen.getByRole("group", { name: t("style.options") });
const moreButton = () => screen.getByRole("button", { name: t("style.more") });
const dialog = () => screen.getByRole("dialog", { name: t("style.options") });
const setTool = (tool: typeof initial.tool) => act(() => useStore.setState({ tool }));

beforeEach(() => {
  useStore.setState(initial, true);
  act(() => {
    useStore.setState({ style: { ...initial.style, rgb: null, fill: null, border: null } });
  });
  render(<StylePanel />);
});

describe("StylePanel", () => {
  it("REQ-ANN-40 offers eight common stroke colors inline", () => {
    expect(swatches(panel(), "style.color").length).toBe(8);
  });

  it("REQ-ANN-40 offers the full palette with distinct accessible names in the More dialog", () => {
    fireEvent.click(moreButton());
    const names = swatches(dialog(), "style.color").map((b) => b.getAttribute("aria-label"));
    expect(names.length).toBe(styleColors.length);
    expect(new Set(names).size).toBe(styleColors.length);
  });

  it("selects an inline color, marks it pressed and resets with Default", () => {
    fireEvent.click(swatches(panel(), "style.color")[1]!);
    expect(useStore.getState().style.rgb).toEqual(styleColors[1]);
    expect(swatches(panel(), "style.color")[1]!.getAttribute("aria-pressed")).toBe("true");
    expect(within(panel()).getByRole("button", { name: t("style.default") }).getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(within(panel()).getByRole("button", { name: t("style.default") }));
    expect(useStore.getState().style.rgb).toBeNull();
  });

  it("REQ-ANN-45 shows only the color, width and opacity options by default", () => {
    expect(within(panel()).queryByRole("group", { name: t("style.fill") })).toBeNull();
    expect(within(panel()).getByRole("group", { name: t("style.width") })).toBeTruthy();
    expect(within(panel()).getByRole("group", { name: t("style.opacity") })).toBeTruthy();
  });

  it("REQ-ANN-45 hides width for markup tools and shows fill and border only for the style tool", () => {
    setTool("highlight");
    expect(within(panel()).queryByRole("group", { name: t("style.width") })).toBeNull();
    expect(within(panel()).queryByRole("group", { name: t("style.opacity") })).toBeNull();

    setTool("style");
    expect(within(panel()).getByRole("group", { name: t("style.fill") })).toBeTruthy();
    expect(within(panel()).getByRole("group", { name: t("style.border") })).toBeTruthy();
  });

  it("REQ-FRM-140 REQ-ANN-65 sets a stroke width preset and marks it pressed", () => {
    fireEvent.click(within(panel()).getByRole("button", { name: `${t("style.width")} 4` }));
    expect(useStore.getState().style.width).toBe(4);
    expect(within(panel()).getByRole("button", { name: `${t("style.width")} 4` }).getAttribute("aria-pressed")).toBe("true");
  });

  it("REQ-FRM-140 REQ-ANN-65 sets an opacity preset", () => {
    fireEvent.click(within(panel()).getByRole("button", { name: `${t("style.opacity")} 50%` }));
    expect(useStore.getState().style.opacity).toBe(0.5);
  });

  it("REQ-ANN-45 opens the More dialog with focus inside and closes it with Escape, returning focus", () => {
    moreButton().focus();
    fireEvent.click(moreButton());
    expect(dialog().contains(document.activeElement)).toBe(true);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(moreButton());
  });

  it("REQ-FRM-140 sets an exact width and opacity in the More dialog", () => {
    fireEvent.click(moreButton());
    fireEvent.change(within(dialog()).getByRole("spinbutton", { name: t("style.width") }), { target: { value: "6.5" } });
    expect(useStore.getState().style.width).toBe(6.5);

    fireEvent.change(within(dialog()).getByRole("slider", { name: t("style.opacity") }), { target: { value: "40" } });
    expect(useStore.getState().style.opacity).toBe(0.4);
  });

  it("REQ-ANN-60 adds a custom RGB color to both palettes in the More dialog and selects it", () => {
    fireEvent.click(moreButton());
    fireEvent.change(within(dialog()).getByLabelText(t("style.custom")), { target: { value: "#0a0b0c" } });
    fireEvent.click(within(dialog()).getByRole("button", { name: t("style.addColor") }));
    expect(useStore.getState().style.rgb).toEqual([10, 11, 12]);
    expect(useStore.getState().customColors).toEqual([[10, 11, 12]]);
    expect(swatches(dialog(), "style.color").length).toBe(styleColors.length + 1);
  });

  it("REQ-ANN-40 selects a fill color and clears it with No fill", () => {
    setTool("style");
    fireEvent.click(swatches(panel(), "style.fill")[2]!);
    expect(useStore.getState().style.fill).toEqual(styleColors[2]);

    fireEvent.click(within(panel()).getByRole("button", { name: t("style.noFill") }));
    expect(useStore.getState().style.fill).toBeNull();
  });

  it("REQ-FRM-100 sets and clears the free text border color", () => {
    setTool("style");
    fireEvent.click(swatches(panel(), "style.border")[1]!);
    expect(useStore.getState().style.border).toEqual(styleColors[1]);
    fireEvent.click(within(panel()).getByRole("button", { name: t("style.noBorder") }));
    expect(useStore.getState().style.border).toBeNull();
  });

  it("REQ-FRM-100 sets and clears the free text font size in the More dialog", () => {
    setTool("freetext");
    fireEvent.click(moreButton());
    const size = within(dialog()).getByLabelText(t("style.fontSize"));
    fireEvent.change(size, { target: { value: "18" } });
    expect(useStore.getState().style.fontSize).toBe(18);
    fireEvent.change(size, { target: { value: "" } });
    expect(useStore.getState().style.fontSize).toBeUndefined();
  });
  it("REQ-ANN-60 shows a custom color as an inline swatch next to the presets", () => {
    act(() => useStore.setState({ customColors: [[10, 11, 12]] }));
    const inline = swatches(panel(), "style.color");
    expect(inline.length).toBe(9);
    fireEvent.click(inline[8]!);
    expect(useStore.getState().style.rgb).toEqual([10, 11, 12]);
  });

  it("REQ-FRM-140 REQ-ANN-65 reaches the 8 pt stroke width preset", () => {
    fireEvent.click(within(panel()).getByRole("button", { name: `${t("style.width")} 8` }));
    expect(useStore.getState().style.width).toBe(8);
  });

  it("REQ-NFR-360 shows a swatch tooltip with the color name on hover", async () => {
    fireEvent.pointerEnter(swatches(panel(), "style.color")[1]!);
    const tip = await screen.findByRole("tooltip");
    expect(tip.textContent).toBe(`${t("style.color")} ${styleColors[1]!.join(", ")}`);
  });
});
