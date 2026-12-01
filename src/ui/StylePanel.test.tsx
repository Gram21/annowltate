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
const chips = () => within(panel()).queryAllByRole("button").filter((b) => b.getAttribute("aria-haspopup") === "true");
const chip = (label: Parameters<typeof translate>[1]) => chips().find((b) => b.textContent?.startsWith(t(label)))!;
const openChip = (label: Parameters<typeof translate>[1]) => {
  fireEvent.click(chip(label));
  return within(panel()).getByRole("group", { name: t(label) });
};
const moreButton = () => screen.getByRole("button", { name: t("style.more") });
const openMore = () => {
  openChip("style.color");
  fireEvent.click(moreButton());
};
const dialog = () => screen.getByRole("dialog", { name: t("style.options") });
const setTool = (tool: typeof initial.tool) => act(() => useStore.setState({ tool }));

beforeEach(() => {
  useStore.setState({ ...initial, tool: "rect" }, true);
  act(() => {
    useStore.setState({ style: { ...initial.style, rgb: null, fill: null, border: null } });
  });
  render(<StylePanel />);
});

describe("StylePanel", () => {
  it("REQ-ANN-40 keeps the bar slim: one chip per field and no swatch until a chip opens", () => {
    expect(swatches(panel(), "style.color").length).toBe(0);
    expect(within(panel()).getAllByRole("button").length).toBe(3);
    expect(chip("style.color").getAttribute("aria-expanded")).toBe("false");
  });

  it("REQ-ANN-40 offers eight common stroke colors in the color popup", () => {
    expect(swatches(openChip("style.color"), "style.color").length).toBe(8);
    expect(chip("style.color").getAttribute("aria-expanded")).toBe("true");
  });

  it("REQ-ANN-40 closes a popup on Escape and on an outside click", () => {
    openChip("style.color");
    fireEvent.keyDown(chip("style.color"), { key: "Escape" });
    expect(within(panel()).queryByRole("group", { name: t("style.color") })).toBeNull();
    expect(document.activeElement).toBe(chip("style.color"));
    openChip("style.width");
    fireEvent.pointerDown(document.body);
    expect(within(panel()).queryByRole("group", { name: t("style.width") })).toBeNull();
  });

  it("REQ-ANN-40 opens one popup at a time", () => {
    openChip("style.color");
    openChip("style.width");
    expect(within(panel()).queryByRole("group", { name: t("style.color") })).toBeNull();
    expect(within(panel()).getByRole("group", { name: t("style.width") })).toBeTruthy();
  });

  it("REQ-ANN-40 offers the full palette with distinct accessible names in the More dialog", () => {
    openMore();
    const names = swatches(dialog(), "style.color").map((b) => b.getAttribute("aria-label"));
    expect(names.length).toBe(styleColors.length);
    expect(new Set(names).size).toBe(styleColors.length);
  });

  it("selects a color from the popup, closes it, marks it pressed on reopen and resets with Default", () => {
    fireEvent.click(swatches(openChip("style.color"), "style.color")[1]!);
    expect(useStore.getState().style.rgb).toEqual(styleColors[1]);
    expect(within(panel()).queryByRole("group", { name: t("style.color") })).toBeNull();
    const reopened = openChip("style.color");
    expect(swatches(reopened, "style.color")[1]!.getAttribute("aria-pressed")).toBe("true");
    expect(within(reopened).getByRole("button", { name: t("style.default") }).getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(within(reopened).getByRole("button", { name: t("style.default") }));
    expect(useStore.getState().style.rgb).toBeNull();
  });

  it("REQ-ANN-45 shows only the color, width and opacity options by default", () => {
    expect(chip("style.fill")).toBeUndefined();
    expect(chip("style.width")).toBeTruthy();
    expect(chip("style.opacity")).toBeTruthy();
  });

  it("REQ-ANN-45 shows no style options while selecting text", () => {
    setTool(null);
    expect(within(panel()).queryAllByRole("button").length).toBe(0);
    setTool("select");
    expect(within(panel()).queryAllByRole("button").length).toBe(0);
  });

  it("REQ-ANN-45 marks yellow as the default highlight color until another is chosen", () => {
    setTool("highlight");
    const yellow = () => within(openChip("style.color")).getByRole("button", { name: `${t("style.color")} 255, 235, 0` });
    expect(yellow().getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(within(panel()).getByRole("button", { name: `${t("style.color")} 220, 40, 40` }));
    expect(within(openChip("style.color")).getByRole("button", { name: `${t("style.color")} 255, 235, 0` }).getAttribute("aria-pressed")).toBe("false");
  });

  it("REQ-ANN-45 keeps a separate color per markup tool", () => {
    setTool("highlight");
    fireEvent.click(within(openChip("style.color")).getByRole("button", { name: `${t("style.color")} 40, 160, 60` }));
    setTool("underline");
    expect(within(openChip("style.color")).getByRole("button", { name: `${t("style.color")} 30, 120, 255` }).getAttribute("aria-pressed")).toBe("true");
    expect(useStore.getState().settings.markColors).toEqual({ highlight: [40, 160, 60] });
    expect(JSON.parse(localStorage.getItem("settings")!).markColors).toEqual({ highlight: [40, 160, 60] });
  });

  it("REQ-ANN-45 resets a markup color to its default", () => {
    setTool("highlight");
    fireEvent.click(within(openChip("style.color")).getByRole("button", { name: `${t("style.color")} 40, 160, 60` }));
    fireEvent.click(within(openChip("style.color")).getByRole("button", { name: new RegExp(t("style.default")) }));
    expect(useStore.getState().settings.markColors).toEqual({});
    expect(within(openChip("style.color")).getByRole("button", { name: `${t("style.color")} 255, 235, 0` }).getAttribute("aria-pressed")).toBe("true");
  });

  it("REQ-ANN-45 hides width for markup tools and shows fill and border only for the style tool", () => {
    setTool("highlight");
    expect(chip("style.width")).toBeUndefined();
    expect(chip("style.opacity")).toBeUndefined();

    setTool("style");
    expect(chip("style.fill")).toBeTruthy();
    expect(chip("style.border")).toBeTruthy();
  });

  it("REQ-FRM-140 REQ-ANN-65 sets a stroke width preset and marks it pressed", () => {
    fireEvent.click(within(openChip("style.width")).getByRole("button", { name: `${t("style.width")} 4` }));
    expect(useStore.getState().style.width).toBe(4);
    expect(within(openChip("style.width")).getByRole("button", { name: `${t("style.width")} 4` }).getAttribute("aria-pressed")).toBe("true");
    expect(chip("style.width").textContent).toContain("4");
  });

  it("REQ-FRM-140 REQ-ANN-65 sets an opacity preset", () => {
    fireEvent.click(within(openChip("style.opacity")).getByRole("button", { name: `${t("style.opacity")} 50%` }));
    expect(useStore.getState().style.opacity).toBe(0.5);
  });

  it("REQ-ANN-45 opens the More dialog with focus inside and closes it with Escape, returning focus", () => {
    openChip("style.color");
    moreButton().focus();
    fireEvent.click(moreButton());
    expect(dialog().contains(document.activeElement)).toBe(true);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(moreButton());
  });

  it("REQ-FRM-140 sets an exact width and opacity in the More dialog", () => {
    openMore();
    fireEvent.change(within(dialog()).getByRole("spinbutton", { name: t("style.width") }), { target: { value: "6.5" } });
    expect(useStore.getState().style.width).toBe(6.5);

    fireEvent.change(within(dialog()).getByRole("slider", { name: t("style.opacity") }), { target: { value: "40" } });
    expect(useStore.getState().style.opacity).toBe(0.4);
  });

  it("REQ-ANN-60 adds a custom RGB color to both palettes in the More dialog and selects it", () => {
    openMore();
    fireEvent.change(within(dialog()).getByLabelText(t("style.custom")), { target: { value: "#0a0b0c" } });
    fireEvent.click(within(dialog()).getByRole("button", { name: t("style.addColor") }));
    expect(useStore.getState().style.rgb).toEqual([10, 11, 12]);
    expect(useStore.getState().customColors).toEqual([[10, 11, 12]]);
    expect(swatches(dialog(), "style.color").length).toBe(styleColors.length + 1);
  });

  it("REQ-ANN-40 selects a fill color and clears it with No fill", () => {
    setTool("style");
    fireEvent.click(swatches(openChip("style.fill"), "style.fill")[2]!);
    expect(useStore.getState().style.fill).toEqual(styleColors[2]);

    fireEvent.click(within(openChip("style.fill")).getByRole("button", { name: t("style.noFill") }));
    expect(useStore.getState().style.fill).toBeNull();
  });

  it("REQ-FRM-100 sets and clears the free text border color", () => {
    setTool("style");
    fireEvent.click(swatches(openChip("style.border"), "style.border")[1]!);
    expect(useStore.getState().style.border).toEqual(styleColors[1]);
    fireEvent.click(within(openChip("style.border")).getByRole("button", { name: t("style.noBorder") }));
    expect(useStore.getState().style.border).toBeNull();
  });

  it("REQ-FRM-100 sets and clears the free text font size in the More dialog", () => {
    setTool("freetext");
    openMore();
    const size = within(dialog()).getByLabelText(t("style.fontSize"));
    fireEvent.change(size, { target: { value: "18" } });
    expect(useStore.getState().style.fontSize).toBe(18);
    fireEvent.change(size, { target: { value: "" } });
    expect(useStore.getState().style.fontSize).toBeUndefined();
  });
  it("REQ-ANN-60 shows a custom color as a popup swatch next to the presets", () => {
    act(() => useStore.setState({ customColors: [[10, 11, 12]] }));
    const inline = swatches(openChip("style.color"), "style.color");
    expect(inline.length).toBe(9);
    fireEvent.click(inline[8]!);
    expect(useStore.getState().style.rgb).toEqual([10, 11, 12]);
  });

  it("REQ-FRM-140 REQ-ANN-65 reaches the 8 pt stroke width preset", () => {
    fireEvent.click(within(openChip("style.width")).getByRole("button", { name: `${t("style.width")} 8` }));
    expect(useStore.getState().style.width).toBe(8);
  });

  it("REQ-NFR-360 shows a swatch tooltip with the color name on hover", async () => {
    fireEvent.pointerEnter(swatches(openChip("style.color"), "style.color")[1]!);
    const tip = await screen.findByRole("tooltip");
    expect(tip.textContent).toBe(`${t("style.color")} ${styleColors[1]!.join(", ")}`);
  });
});
