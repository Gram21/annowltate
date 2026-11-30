import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { contrast, labelInk } from "./contrast";

const css = readFileSync(new URL("../ui/theme.css", import.meta.url), "utf8");

const expand = (hex: string) => (hex.length === 4 ? `#${[...hex.slice(1)].map((c) => c + c).join("")}` : hex);
const tokens = (selector: RegExp): Record<string, string> => {
  const block = css.match(selector)?.[1] ?? "";
  return Object.fromEntries([...block.matchAll(/--([\w-]+):\s*(#(?:[0-9a-f]{3}){1,2})\b/gi)].map((m) => [m[1]!, expand(m[2]!)]));
};
const light = tokens(/^:root \{([^}]*)\}/m);
const dark = { ...light, ...tokens(/:root\[data-theme="dark"\] \{([^}]*)\}/) };
const system = { ...light, ...tokens(/prefers-color-scheme: dark\) \{\s*:root:not\(\[data-theme\]\) \{([^}]*)\}/) };
const themes = [light, dark, system];

const text = [
  ["fg", "canvas"], ["fg", "bar"], ["fg", "chrome"], ["fg", "hover"],
  ["muted", "canvas"], ["muted", "bar"], ["muted", "chrome"], ["muted", "hover"],
  ["on-accent", "accent"],
] as const;

test("REQ-NFR-220 text tokens meet WCAG AA 4.5:1 in all themes", () => {
  for (const theme of themes) {
    for (const [fg, bg] of text) {
      expect(contrast(theme[fg]!, theme[bg]!), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
  }
});

test("REQ-NFR-220 accent meets 3:1 against every surface in all themes", () => {
  for (const theme of themes) {
    for (const bg of ["bar", "canvas", "chrome", "hover"] as const) {
      expect(contrast(theme.accent!, theme[bg]!), `accent on ${bg}`).toBeGreaterThanOrEqual(3);
    }
  }
});

test("REQ-NFR-220 active tab indicator meets 3:1 against the tab surfaces in all themes", () => {
  for (const theme of themes) {
    for (const bg of ["canvas", "chrome"] as const) {
      expect(contrast(theme.accent2!, theme[bg]!), `accent2 on ${bg}`).toBeGreaterThanOrEqual(3);
    }
  }
});

test("REQ-NFR-220 input borders meet 3:1 against bar and canvas in all themes", () => {
  for (const theme of themes) {
    for (const bg of ["bar", "canvas"] as const) {
      expect(contrast(theme.control!, theme[bg]!), `control on ${bg}`).toBeGreaterThanOrEqual(3);
    }
  }
});

test("REQ-NFR-220 group labels use the ink with higher contrast", () => {
  for (const color of ["#3d7a9c", "#e8823f", "#6aa84f", "#a64d79", "#c9a227"]) {
    expect(contrast(labelInk(color), color)).toBeGreaterThanOrEqual(4.5);
  }
  expect(labelInk("#e8823f")).toBe("#000000");
  expect(labelInk("#3d7a9c")).toBe("#ffffff");
});

test("REQ-CFG-20 the system theme follows the operating system dark mode by media query", () => {
  expect(css).toContain("@media (prefers-color-scheme: dark) {\n  :root:not([data-theme]) {");
  expect(system).toEqual(dark);
});

test("REQ-CFG-30 inverted pages invert lightness and rotate hue back", () => {
  expect(css).toContain(':root[data-invert] .page { filter: invert(1) hue-rotate(180deg); }');
});
