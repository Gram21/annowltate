// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { translate } from "../model/i18n";
import { defaultPrintOptions } from "../model/print";
import { useStore } from "../state/store";
import { About } from "./About";
import { GroupDialog } from "./GroupDialog";
import { Meta } from "./Meta";
import { OcrComponents } from "./OcrComponents";
import { Pdfa } from "./Pdfa";
import { PrintDialog } from "./PrintDialog";
import { Settings } from "./Settings";
import { SignAdd } from "./Signatures";
import { StylePanel } from "./StylePanel";
import { Unlock } from "./Unlock";
import { UpdateDialog } from "./UpdateDialog";
import { Xmp } from "./Xmp";

const initial = useStore.getState();
const page = { width: 612, height: 792 };
type State = Partial<ReturnType<typeof useStore.getState>>;
type Key = keyof ReturnType<typeof useStore.getState>;

const closeOf = (dialog: HTMLElement) => dialog.querySelector<HTMLButtonElement>(".dialog-header > .dialog-close");

beforeEach(() => {
  useStore.setState(initial, true);
  useStore.setState({ locale: "en" });
});

const dialogs: [string, State, ComponentType, Key][] = [
  ["Settings", { settingsOpen: true }, Settings, "settingsOpen"],
  ["group", { groupEdit: { mode: "rename", tab: 0 } }, GroupDialog, "groupEdit"],
  ["metadata", { meta: ["T", "A", "S", "K"] }, Meta, "meta"],
  ["PDF/A", { pdfa: { blockers: [], ghostscript: false, unicode: false, removed: null, error: null } }, Pdfa, "pdfa"],
  ["signature", { signAdd: true }, SignAdd, "signAdd"],
  ["about", { aboutOpen: true }, About, "aboutOpen"],
  ["unlock", { unlock: { doc: 1, name: "a.pdf", wrong: false } }, Unlock, "unlock"],
  ["XMP", { xmp: "<x:xmpmeta/>" }, Xmp, "xmp"],
  ["print", { docs: { 4: { id: 4, rev: 0, pages: Array(5).fill(page) } } as never, printAsk: { doc: 4, opts: { ...defaultPrintOptions }, picked: [], current: 1 } }, PrintDialog, "printAsk"],
  ["OCR components", { componentsOpen: true }, OcrComponents, "componentsOpen"],
  ["update details", { updateDetailsOpen: true, update: { ...initial.update, phase: "available", version: "0.8.0" } }, UpdateDialog, "updateDetailsOpen"],
];

describe("REQ-CFG-200 dialog close button", () => {
  it.each(dialogs)("%s dialog has a close button in a header that closes the dialog", (_name, state, Dialog, key) => {
    act(() => useStore.setState(state));
    const { getByRole, unmount } = render(<Dialog />);
    const close = closeOf(getByRole("dialog"));
    expect(close).not.toBeNull();
    expect(close!.getAttribute("aria-label")).toBe("Close");
    fireEvent.click(close!);
    expect(useStore.getState()[key]).toBeFalsy();
    unmount();
  });

  it("REQ-CFG-200 the StylePanel options dialog has a close button that closes it", () => {
    act(() => useStore.setState({ tool: "rect" }));
    render(<StylePanel />);
    fireEvent.click(screen.getAllByRole("button").find((b) => b.textContent?.startsWith(translate("en", "style.color")))!);
    fireEvent.click(screen.getByRole("button", { name: translate("en", "style.more") }));
    const dialog = screen.getByRole("dialog", { name: translate("en", "style.options") });
    fireEvent.click(closeOf(dialog)!);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("REQ-CFG-200 Escape still closes a dialog that has a close button", () => {
    act(() => useStore.setState({ aboutOpen: true }));
    render(<About />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(useStore.getState().aboutOpen).toBe(false);
  });

  it("REQ-CFG-200 the close button is not the first control that receives focus", () => {
    act(() => useStore.setState({ meta: ["T", "A", "S", "K"] }));
    const { getByRole } = render(<Meta />);
    const dialog = getByRole("dialog");
    expect(document.activeElement).toBe(dialog.querySelector("input"));
  });

  it("REQ-CFG-200 the close button has a name in German", () => {
    act(() => useStore.setState({ aboutOpen: true, locale: "de" }));
    render(<About />);
    expect(closeOf(screen.getByRole("dialog"))!.getAttribute("aria-label")).toBe("Schließen");
  });
});
