// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { builtins } from "../model/profiles";
import { useStore } from "../state/store";
import { App } from "./App";
import { placeTip, Tip } from "./Tooltip";

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  subscribeMenu: () => undefined,
  loadRecent: vi.fn(async () => []),
}));

const initial = useStore.getState();
const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

beforeEach(() => {
  useStore.setState(initial, true);
});

describe("placeTip", () => {
  const view = { width: 400, height: 300 };
  const size = { width: 120, height: 40 };

  it("REQ-CFG-190 centres the tip below the anchor", () => {
    const anchor = { top: 50, bottom: 70, left: 180, width: 40 };
    expect(placeTip(anchor, size, view)).toEqual({ top: 76, left: 140 });
  });
  it("REQ-CFG-190 keeps the tip inside the left and right edge", () => {
    expect(placeTip({ top: 50, bottom: 70, left: 0, width: 10 }, size, view).left).toBe(8);
    expect(placeTip({ top: 50, bottom: 70, left: 390, width: 10 }, size, view).left).toBe(272);
  });
  it("REQ-CFG-190 shows the tip above the anchor when it does not fit below", () => {
    const anchor = { top: 260, bottom: 280, left: 100, width: 40 };
    expect(placeTip(anchor, size, view).top).toBe(214);
  });
});

describe("Tip", () => {
  const renderTip = (shortcuts?: string[]) =>
    render(
      <Tip label="Open" shortcuts={shortcuts}>
        <button aria-label="Open">icon</button>
      </Tip>,
    );

  it("REQ-CFG-190 shows the label and shortcut after hover", async () => {
    renderTip(["Ctrl+O"]);
    const button = screen.getByRole("button", { name: "Open" });
    fireEvent.pointerEnter(button);
    expect(screen.queryByRole("tooltip")).toBeNull();
    const tip = await screen.findByRole("tooltip");
    expect(tip.textContent).toBe("OpenShortcut: Ctrl+O");
    expect(button.getAttribute("aria-describedby")).toBe(tip.id);
  });
  it("REQ-CFG-190 shows only the label when no shortcut exists", async () => {
    renderTip();
    fireEvent.pointerEnter(screen.getByRole("button", { name: "Open" }));
    expect((await screen.findByRole("tooltip")).textContent).toBe("Open");
  });
  it("REQ-CFG-190 shows immediately on keyboard focus and hides on blur", () => {
    renderTip(["Ctrl+O"]);
    const button = screen.getByRole("button", { name: "Open" });
    act(() => button.focus());
    expect(screen.getByRole("tooltip").textContent).toContain("Ctrl+O");
    act(() => button.blur());
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
  it("REQ-CFG-190 dismisses with Escape until the next hover or focus", async () => {
    renderTip(["Ctrl+O"]);
    const button = screen.getByRole("button", { name: "Open" });
    act(() => button.focus());
    fireEvent.keyDown(button, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
    act(() => button.blur());
    act(() => button.focus());
    expect(screen.getByRole("tooltip")).not.toBeNull();
  });
  it("REQ-CFG-190 stays open while the pointer moves onto the tip", async () => {
    renderTip(["Ctrl+O"]);
    const button = screen.getByRole("button", { name: "Open" });
    fireEvent.pointerEnter(button);
    const tip = await screen.findByRole("tooltip");
    fireEvent.pointerLeave(button);
    fireEvent.pointerEnter(tip);
    await pause(200);
    expect(screen.getByRole("tooltip")).not.toBeNull();
    fireEvent.pointerLeave(tip);
    await pause(200);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});

describe("Tip accessibility", () => {
  it("REQ-NFR-360 Escape dismisses the tooltip and still reaches other Escape handlers", () => {
    const onEscape = vi.fn();
    render(
      <div onKeyDown={(e) => e.key === "Escape" && onEscape()}>
        <Tip label="Open" shortcuts={["Ctrl+O"]}>
          <button aria-label="Open">icon</button>
        </Tip>
      </div>,
    );
    const button = screen.getByRole("button", { name: "Open" });
    act(() => button.focus());
    fireEvent.keyDown(button, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(onEscape).toHaveBeenCalledTimes(1);
  });
  it("REQ-NFR-360 shows the tooltip for a disabled button and blocks its click", async () => {
    const onClick = vi.fn();
    render(
      <Tip label="Save">
        <button aria-label="Save" disabled onClick={onClick}>icon</button>
      </Tip>,
    );
    const button = screen.getByRole("button", { name: "Save" });
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.hasAttribute("disabled")).toBe(false);
    act(() => button.focus());
    expect(screen.getByRole("tooltip").textContent).toBe("Save");
    fireEvent.click(button);
    expect(onClick).not.toHaveBeenCalled();
  });
  it("REQ-CFG-190 lists every shortcut binding of a command", () => {
    render(
      <Tip label="Open" shortcuts={["Ctrl+O", "Ctrl+Shift+O"]}>
        <button aria-label="Open">icon</button>
      </Tip>,
    );
    act(() => screen.getByRole("button", { name: "Open" }).focus());
    expect(screen.getByRole("tooltip").textContent).toBe("OpenShortcut: Ctrl+O, Ctrl+Shift+O");
  });
});

describe("toolbar tooltips", () => {
  it("REQ-CFG-190 reflects a customised shortcut of the active profile", () => {
    const mine = { ...builtins[0]!, name: "Mine", shortcuts: { ...builtins[0]!.shortcuts, open: ["mod+j"] } };
    useStore.setState({ settings: { active: "Mine", custom: [mine], coverPage: false, update_check: true, redactFill: "#000000" } });
    render(<App />);
    const toolbar = within(screen.getByRole("banner"));
    act(() => toolbar.getByRole("button", { name: "Open" }).focus());
    expect(screen.getByRole("tooltip").textContent).toBe("OpenShortcut: Ctrl+J");
  });
});
