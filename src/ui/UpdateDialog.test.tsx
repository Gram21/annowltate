// @vitest-environment jsdom
import { beforeEach, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { defaultSettings } from "../model/profiles";
import type { ReleaseNote } from "../model/releaseNotes";
import { useStore } from "../state/store";
import { UpdateDialog } from "./UpdateDialog";

const up = vi.hoisted(() => ({
  updateInstall: vi.fn(async () => undefined),
  updateRelaunch: vi.fn(async () => undefined),
  updateCheck: vi.fn(async () => null),
  updateReleaseNotes: vi.fn<() => Promise<ReleaseNote[]>>(async () => []),
}));
vi.mock("../platform/updater", () => up);

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  useStore.setState(initial, true);
  useStore.setState({ locale: "en", settings: defaultSettings() });
});

const openWith = (update: Partial<typeof initial.update>) =>
  act(() =>
    useStore.setState({
      updateDetailsOpen: true,
      update: { ...initial.update, phase: "available", version: "0.8.0", currentVersion: "0.7.0", ...update },
    }),
  );

it("REQ-PLT-50 shows all release notes between the installed and new versions with install, later and skip buttons", () => {
  openWith({
    notesStatus: "loaded",
    releaseNotes: [
      { version: "0.8.0", date: "2026-12-29", body: "### Added\n\n- Install with `Homebrew`." },
      { version: "0.7.2", date: "2026-12-22", body: "### Fixed\n\n- Sharp tiles." },
    ],
  });
  render(<UpdateDialog />);
  const dialog = screen.getByRole("dialog", { name: "Update 0.8.0 details" });
  expect(dialog.textContent).toContain("Installed 0.7.0 → New 0.8.0");
  expect(dialog.textContent).toContain("v0.8.0");
  expect(dialog.textContent).toContain("2026-12-29");
  expect(dialog.textContent).toContain("Homebrew");
  expect(dialog.textContent).toContain("v0.7.2");
  expect(dialog.textContent).toContain("Sharp tiles.");
  expect(screen.getByRole("button", { name: t("update.install") })).toBeTruthy();
  expect(screen.getByRole("button", { name: t("update.later") })).toBeTruthy();
  expect(screen.getByRole("button", { name: t("update.skip") })).toBeTruthy();
});

it("REQ-PLT-50 install closes the dialog and triggers updateInstall", () => {
  openWith({ notesStatus: "loaded", releaseNotes: [] });
  render(<UpdateDialog />);
  fireEvent.click(screen.getByRole("button", { name: t("update.install") }));
  expect(useStore.getState().updateDetailsOpen).toBe(false);
  expect(up.updateInstall).toHaveBeenCalledTimes(1);
});

it("REQ-PLT-50 later closes the dialog and dismisses the update banner", () => {
  openWith({ notesStatus: "loaded", releaseNotes: [] });
  render(<UpdateDialog />);
  fireEvent.click(screen.getByRole("button", { name: t("update.later") }));
  expect(useStore.getState().updateDetailsOpen).toBe(false);
  expect(useStore.getState().update.phase).toBe("idle");
  expect(useStore.getState().settings.skippedVersion).toBeUndefined();
});

it("REQ-PLT-50 skip this version saves skippedVersion and dismisses the update", () => {
  openWith({ notesStatus: "loaded", releaseNotes: [] });
  render(<UpdateDialog />);
  fireEvent.click(screen.getByRole("button", { name: t("update.skip") }));
  expect(useStore.getState().updateDetailsOpen).toBe(false);
  expect(useStore.getState().update.phase).toBe("idle");
  expect(useStore.getState().settings.skippedVersion).toBe("0.8.0");
});

it("REQ-PLT-50 shows loading state and error state with retry", async () => {
  openWith({ notesStatus: "loading", releaseNotes: [] });
  render(<UpdateDialog />);
  expect(screen.getByRole("status").textContent).toContain(t("update.loadingNotes"));

  openWith({ notesStatus: "error", releaseNotes: [] });
  expect(screen.getByRole("alert").textContent).toContain(t("update.notesError"));

  up.updateReleaseNotes.mockResolvedValueOnce([{ version: "0.8.0", date: null, body: "- Loaded" }]);
  fireEvent.click(screen.getByRole("button", { name: t("update.retry") }));
  await vi.waitFor(() => expect(screen.getByText("Loaded")).toBeTruthy());
});

it("REQ-PLT-50 translates labels in German", () => {
  act(() => useStore.setState({ locale: "de" }));
  openWith({ notesStatus: "loaded", releaseNotes: [] });
  render(<UpdateDialog />);
  expect(screen.getByRole("dialog", { name: "Details zu Update 0.8.0" })).toBeTruthy();
  expect(screen.getByRole("button", { name: translate("de", "update.skip") })).toBeTruthy();
  expect(screen.getByRole("button", { name: translate("de", "update.later") })).toBeTruthy();
  expect(screen.getByRole("button", { name: translate("de", "update.install") })).toBeTruthy();
});
