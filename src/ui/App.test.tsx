// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { App } from "./App";

const closeDoc = vi.hoisted(() => vi.fn(async () => undefined));

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  loadRecent: vi.fn(async () => []),
  closeDoc,
}));

const t = (key: Parameters<typeof translate>[1]) => translate("en", key);
const initial = useStore.getState();

const showPlaceholder = (missing: boolean, relocate = vi.fn()) => {
  act(() => {
    useStore.setState({
      tabs: [{ id: 7, title: "a.pdf" }],
      active: 7,
      placeholders: { 7: { path: "/x/a.pdf", missing } },
      relocate,
    });
  });
  render(<App />);
  return relocate;
};

beforeEach(() => {
  useStore.setState(initial, true);
  closeDoc.mockClear();
});

describe("placeholder tab view", () => {
  it("REQ-TAB-170 shows notice, path, relocate and close for a missing file", () => {
    const relocate = showPlaceholder(true);

    expect(screen.getByText(t("tab.missing"))).toBeTruthy();
    expect(screen.getByText("/x/a.pdf")).toBeTruthy();
    const view = within(screen.getByRole("status"));
    fireEvent.click(view.getByRole("button", { name: t("tab.relocate") }));
    expect(relocate).toHaveBeenCalledWith(7);
    fireEvent.click(view.getByRole("button", { name: t("tab.close") }));
    expect(closeDoc).toHaveBeenCalledWith(7);
  });

  it("REQ-TAB-180 shows only a loading notice for a pending background tab", () => {
    showPlaceholder(false);

    expect(screen.getByText(t("tab.loading"))).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("tab.relocate") })).toBeNull();
    expect(screen.queryByText(t("tab.missing"))).toBeNull();
  });
});
