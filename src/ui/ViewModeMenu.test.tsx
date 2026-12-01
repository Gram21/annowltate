// @vitest-environment jsdom
import { beforeEach, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { ViewModeMenu } from "./ViewModeMenu";

const initial = useStore.getState();
beforeEach(() => useStore.setState({ ...initial, locale: "en", mode: "continuous" }, true));

it("REQ-VIW-200 the view button opens a list of modes and applies the chosen one", () => {
  render(<ViewModeMenu disabled={false} shortcuts={[]} />);
  fireEvent.click(screen.getByRole("button", { name: translate("en", "cmd.viewMode") }));
  expect(screen.getAllByRole("menuitemradio")).toHaveLength(4);
  expect(screen.getByRole("menuitemradio", { name: translate("en", "view.continuous") }).getAttribute("aria-checked")).toBe("true");
  fireEvent.click(screen.getByRole("menuitemradio", { name: translate("en", "view.grid") }));
  expect(useStore.getState().mode).toBe("grid");
  expect(screen.queryByRole("menu")).toBeNull();
});
