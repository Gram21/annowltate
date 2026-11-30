import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

const stylesheets = readdirSync(new URL(".", import.meta.url))
  .filter((f) => f.endsWith(".css"))
  .map((f) => ({ name: f, css: readFileSync(new URL(f, import.meta.url), "utf8") }));

test("REQ-NFR-330 interface font sizes use rem, so browser text size changes apply", () => {
  expect(stylesheets.length).toBeGreaterThan(1);
  for (const { name, css } of stylesheets) {
    expect(css.match(/\bfont(?:-size)?\s*:[^;}]*\d\s*px\b/g) ?? [], name).toEqual([]);
  }
});
