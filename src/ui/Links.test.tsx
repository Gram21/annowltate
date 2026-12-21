// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { Links } from "./Page";

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  loadLinks: vi.fn(async () => [
    { x: 0, y: 0, width: 10, height: 10, target: { kind: "uri", uri: "https://example.org/a" } },
    { x: 0, y: 20, width: 10, height: 10, target: { kind: "page", page: 4 } },
  ]),
}));

describe("Links", () => {
  it("REQ-VIW-280 shows the web address as the link title and names the target page of an internal link", async () => {
    await act(async () => void render(<Links doc={1} rev={0} page={0} zoom={1} />));
    const [web, internal] = screen.getAllByRole("link");
    expect(web!.getAttribute("title")).toBe("https://example.org/a");
    expect(internal!.getAttribute("aria-label")).toMatch(/5$/);
  });
});
