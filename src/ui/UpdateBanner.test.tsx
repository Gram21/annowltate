// @vitest-environment jsdom
import { beforeEach, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { UpdateBanner } from "./UpdateBanner";

const up = vi.hoisted(() => ({
  updateInstall: vi.fn(async () => undefined),
  updateRelaunch: vi.fn(async () => undefined),
  updateCheck: vi.fn(async () => null),
  updateReleaseNotes: vi.fn(async () => []),
}));
vi.mock("../platform/updater", () => up);

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState(initial, true);
});

const show = (update: Partial<typeof initial.update>) => act(() => useStore.setState({ update: { ...initial.update, ...update } }));

it("REQ-PLT-50 offers install, later and details buttons for an available release", () => {
  render(<UpdateBanner />);
  show({ phase: "available", version: "1.2.3", currentVersion: "1.0.0", notes: "Fixes PDF export" });
  expect(screen.getByRole("status").textContent).toContain("Update 1.2.3 available.");
  expect(screen.getByRole("button", { name: t("update.install") })).toBeTruthy();
  expect(screen.getByRole("button", { name: t("update.later") })).toBeTruthy();
  expect(screen.getByRole("button", { name: t("update.details") })).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: t("update.details") }));
  expect(useStore.getState().updateDetailsOpen).toBe(true);
  expect(up.updateReleaseNotes).toHaveBeenCalledWith("1.0.0", "1.2.3");

  fireEvent.click(screen.getByRole("button", { name: t("update.install") }));
  expect(up.updateInstall).toHaveBeenCalledTimes(1);
});

it("REQ-PLT-50 later hides the banner without installing", () => {
  render(<UpdateBanner />);
  show({ phase: "available", version: "1.2.3", notes: "" });
  fireEvent.click(screen.getByRole("button", { name: t("update.later") }));
  expect(screen.queryByRole("status")).toBeNull();
  expect(up.updateInstall).not.toHaveBeenCalled();
});

it("REQ-PLT-50 shows download progress while installing", () => {
  render(<UpdateBanner />);
  show({ phase: "downloading", progress: 0.4 });
  expect(screen.getByRole("progressbar").getAttribute("value")).toBe("0.4");
});

it("REQ-PLT-50 shows an alert when the check or install fails", () => {
  render(<UpdateBanner />);
  show({ phase: "error" });
  expect(screen.getByRole("alert").textContent).toContain(t("update.error"));
  fireEvent.click(screen.getByRole("button", { name: t("update.close") }));
  expect(screen.queryByRole("alert")).toBeNull();
});

it("REQ-PLT-50 uses the German catalog when the locale is German", () => {
  render(<UpdateBanner />);
  show({ phase: "available", version: "1.2.3", notes: "" });
  act(() => useStore.setState({ locale: "de" }));
  expect(screen.getByRole("status").textContent).toContain("Update 1.2.3 ist verfügbar.");
  expect(screen.getByRole("button", { name: translate("de", "update.install") })).toBeTruthy();
  expect(screen.getByRole("button", { name: translate("de", "update.details") })).toBeTruthy();
});

it("REQ-PLT-50 renders nothing while idle", () => {
  const { container } = render(<UpdateBanner />);
  expect(container.innerHTML).toBe("");
});
