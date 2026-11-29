// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { run, useStore } from "../state/store";
import { About } from "./About";

const initial = useStore.getState();

beforeEach(() => {
  useStore.setState(initial, true);
  render(<About />);
});

describe("About", () => {
  it("REQ-PLT-130 help.about shows version and license", () => {
    expect(screen.queryByRole("dialog")).toBeNull();
    act(() => run("help.about"));
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.getByText(/0\.0\.1/)).toBeTruthy();
    expect(screen.getByText(/GPL-3\.0-only/)).toBeTruthy();
  });
});
