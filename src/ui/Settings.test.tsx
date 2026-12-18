// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { defaultSettings } from "../model/profiles";
import { saveAuthor, saveEditorCommand, saveSessionStart, saveSettle, useStore } from "../state/store";
import { Settings } from "./Settings";

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadEditorCommand: vi.fn(async () => []),
  saveEditorCommand: vi.fn(async () => undefined),
  loadSessionStart: vi.fn(async () => "restore"),
  saveSessionStart: vi.fn(async () => undefined),
  loadSettle: vi.fn(async () => 300),
  saveSettle: vi.fn(async () => undefined),
  loadAuthor: vi.fn(async () => "Ada"),
  saveAuthor: vi.fn(async () => undefined),
}));

const updates = vi.hoisted(() => ({ updateCheck: vi.fn(async () => null) }));
vi.mock("../platform/updater", () => updates);

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

const customProfile = (shortcuts: Record<string, string[]>) => ({
  active: "Mine",
  coverPage: false,
  update_check: true,
  redactFill: "#000000",
  custom: [{ name: "Mine", toolbar: [["zoomIn", "zoomOut"]], shortcuts }],
});

const openSettings = () => act(() => useStore.setState({ settingsOpen: true }));

beforeEach(() => {
  useStore.setState(initial, true);
  localStorage.clear();
});

describe("Settings dialog", () => {
  it("REQ-CFG-210 groups the settings in profile, general, updates, and SyncTeX sections", async () => {
    render(<Settings />);
    openSettings();
    for (const key of ["settings.sectionProfile", "settings.sectionGeneral", "settings.sectionUpdates", "settings.synctex"] as const) {
      expect(await screen.findByRole("heading", { level: 2, name: t(key) })).toBeTruthy();
    }
  });

  it("REQ-TAB-160 REQ-TAB-161 REQ-TAB-162 shows the session start mode restore and saves a change", async () => {
    render(<Settings />);
    openSettings();
    const select = (await screen.findByDisplayValue(t("settings.sessionStart.restore"))) as HTMLSelectElement;
    expect(select.value).toBe("restore");

    fireEvent.change(select, { target: { value: "ask" } });
    expect(saveSessionStart).toHaveBeenCalledWith("ask");
  });

  it("REQ-SYN-80 says the editor command is unchanged when the user declines the native confirmation", async () => {
    vi.mocked(saveEditorCommand).mockRejectedValueOnce({ code: "synctex.editor_declined", detail: "" });
    render(<Settings />);
    openSettings();
    fireEvent.click(screen.getByRole("button", { name: t("settings.synctexSave") }));
    expect((await screen.findByRole("alert")).textContent).toBe(t("synctex.editor_declined"));
  });

  it("REQ-PLT-60 shows the update check on and stores an opt-out", () => {
    render(<Settings />);
    openSettings();
    const box = screen.getByRole("checkbox", { name: t("settings.updateCheck") }) as HTMLInputElement;
    expect(box.checked).toBe(true);

    fireEvent.click(box);
    expect(useStore.getState().settings.update_check).toBe(false);
    expect(JSON.parse(localStorage.getItem("settings")!).update_check).toBe(false);
  });

  it("REQ-PLT-50 the check for updates button runs a manual check", async () => {
    render(<Settings />);
    openSettings();
    fireEvent.click(screen.getByRole("button", { name: t("settings.checkUpdates") }));
    await vi.waitFor(() => expect(updates.updateCheck).toHaveBeenCalledTimes(1));
    expect(useStore.getState().update.phase).toBe("upToDate");
  });

  it("REQ-LIV-40 shows the settle interval and saves a value inside 100 to 5000 ms", async () => {
    render(<Settings />);
    openSettings();
    const box = (await screen.findByLabelText(t("settings.settle"))) as HTMLInputElement;
    expect(box.value).toBe("300");

    fireEvent.change(box, { target: { value: "50" } });
    fireEvent.blur(box);
    expect(saveSettle).toHaveBeenCalledWith(100);
    fireEvent.change(box, { target: { value: "9000" } });
    fireEvent.blur(box);
    expect(saveSettle).toHaveBeenLastCalledWith(5000);
  });

  it("REQ-ANN-110 loads the author name and saves an edited one", async () => {
    render(<Settings />);
    openSettings();
    const input = (await screen.findByLabelText(t("settings.author"))) as HTMLInputElement;
    await act(async () => undefined);
    expect(input.value).toBe("Ada");

    fireEvent.change(input, { target: { value: "Bob" } });
    fireEvent.click(screen.getByRole("button", { name: t("settings.authorSave") }));
    expect(saveAuthor).toHaveBeenCalledWith("Bob");
  });

  it("renders nothing while closed and closes with the Close button", () => {
    render(<Settings />);
    expect(screen.queryByRole("dialog")).toBeNull();

    openSettings();
    expect(screen.getByRole("dialog", { name: t("cmd.settings") })).toBeTruthy();

    fireEvent.click(screen.getAllByRole("button", { name: t("settings.close") }).at(-1)!);
    expect(useStore.getState().settingsOpen).toBe(false);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("REQ-NFR-210 closes on Escape and returns focus to the opening control", () => {
    render(
      <>
        <button>Opener</button>
        <Settings />
      </>,
    );
    const opener = screen.getByRole("button", { name: "Opener" });
    opener.focus();

    openSettings();
    expect(document.activeElement).toBe(screen.getByRole("dialog").querySelector("select"));

    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    expect(useStore.getState().settingsOpen).toBe(false);
    expect(document.activeElement).toBe(opener);
  });

  it("REQ-NFR-210 keeps Tab and Shift+Tab inside the dialog", () => {
    render(
      <>
        <Settings />
        <button>Outside</button>
      </>,
    );
    openSettings();
    const first = screen.getByRole("dialog").querySelector(".dialog-close")!;
    const last = screen.getAllByRole("button", { name: t("settings.close") }).at(-1)!;

    last.focus();
    fireEvent.keyDown(last, { key: "Tab" });
    expect(document.activeElement).toBe(first);

    fireEvent.keyDown(first, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(last);

    screen.getByRole("button", { name: "Outside" }).focus();
    fireEvent.keyDown(document.activeElement!, { key: "Tab" });
    expect(document.activeElement).toBe(first);
  });

  it("REQ-CFG-120 shows a shortcut conflict and blocks save until it is resolved", () => {
    useStore.setState({ settingsOpen: true, settings: customProfile({ zoomIn: ["mod+="], zoomOut: ["mod+-"] }) });
    render(<Settings />);
    const zoomOut = screen.getByLabelText(t("cmd.zoomOut"));
    const save = screen.getByRole("button", { name: t("settings.save") });
    expect(save.hasAttribute("disabled")).toBe(false);

    fireEvent.keyDown(zoomOut, { key: "=", ctrlKey: true });
    expect(screen.getByRole("alert").textContent).toContain(t("settings.conflict"));
    expect(screen.getByRole("alert").textContent).toContain("mod+=");
    expect(save.hasAttribute("disabled")).toBe(true);

    fireEvent.keyDown(zoomOut, { key: "-", ctrlKey: true });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(save.hasAttribute("disabled")).toBe(false);

    fireEvent.click(save);
    expect(useStore.getState().settings.custom[0]?.shortcuts.zoomOut).toEqual(["mod+-"]);
  });

  it("shows the read-only notice instead of the profile editor for built-in profiles", () => {
    useStore.setState({ settingsOpen: true, settings: defaultSettings() });
    render(<Settings />);
    expect(screen.getByText(t("settings.readOnly"))).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("settings.save") })).toBeNull();
  });
});
