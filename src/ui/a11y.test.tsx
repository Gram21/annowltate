// @vitest-environment jsdom
import { expect, test, vi } from "vitest";
import { render } from "@testing-library/react";
import { App } from "./App";

vi.mock("../state/store", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../state/store")>()),
  subscribeDocs: () => undefined,
  loadRecent: vi.fn(async () => []),
}));

const controls = "button, input, select, textarea, [role=button], [role=tab], [role=menuitem], [role=checkbox], [role=switch]";

const nameOf = (el: Element) => {
  const byId = (el.getAttribute("aria-labelledby") ?? "").split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ");
  const labels = "labels" in el ? Array.from((el as HTMLInputElement).labels ?? []).map((l) => l.textContent ?? "").join(" ") : "";
  return [el.getAttribute("aria-label"), byId, labels, el.textContent, el.getAttribute("title")].join("").trim();
};

test("REQ-NFR-230 every control in the default window has an accessible name", () => {
  const { container } = render(<App />);
  const all = Array.from(container.querySelectorAll(controls));
  expect(all.length).toBeGreaterThan(10);
  const unnamed = all.filter((el) => !nameOf(el)).map((el) => el.outerHTML.slice(0, 120));
  expect(unnamed).toEqual([]);
});
