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
const lightMore = { ...light, ...tokens(/prefers-contrast: more\) \{\s*:root \{([^}]*)\}/) };
const darkMore = { ...dark, ...tokens(/prefers-contrast: more\) \{[\s\S]*?:root\[data-theme="dark"\] \{([^}]*)\}/) };
const systemMore = { ...system, ...tokens(/prefers-contrast: more\) and \(prefers-color-scheme: dark\) \{\s*:root:not\(\[data-theme\]\) \{([^}]*)\}/) };
const themes = [light, dark, system, lightMore, darkMore, systemMore];

const text = [
  ["fg", "canvas"], ["fg", "bar"], ["fg", "chrome"], ["fg", "hover"],
  ["muted", "canvas"], ["muted", "bar"], ["muted", "chrome"], ["muted", "hover"],
  ["on-accent", "accent"],
] as const;

const scale = (hex: string, factor: number) => `#${[1, 3, 5].map((i) => Math.round(parseInt(hex.slice(i, i + 2), 16) * factor).toString(16).padStart(2, "0")).join("")}`;

test("REQ-NFR-220 every theme defines the same colour tokens as the light theme", () => {
  for (const theme of themes) expect(Object.keys(theme).sort()).toEqual(Object.keys(light).sort());
});

test("REQ-NFR-220 text tokens meet WCAG AA 4.5:1 in all themes", () => {
  for (const theme of themes) {
    for (const [fg, bg] of text) {
      expect(contrast(theme[fg]!, theme[bg]!), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
  }
});

test("REQ-NFR-300 text tokens meet WCAG AAA 7:1 when more contrast is requested", () => {
  for (const theme of [lightMore, darkMore, systemMore]) {
    for (const [fg, bg] of text.filter(([f]) => f !== "on-accent")) {
      expect(contrast(theme[fg]!, theme[bg]!), `${fg} on ${bg}`).toBeGreaterThanOrEqual(7);
    }
  }
});

test("REQ-NFR-220 primary button text keeps 4.5:1 in its hover state in all themes", () => {
  const percent = Number(css.match(/\.primary:hover \{ background: color-mix\(in srgb, var\(--accent\) (\d+)%, #000\)/)?.[1]);
  expect(percent).toBeGreaterThan(0);
  for (const theme of themes) {
    expect(contrast(theme["on-accent"]!, scale(theme.accent!, percent / 100)), "on-accent on hover").toBeGreaterThanOrEqual(4.5);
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

const declarations = (selector: string) => {
  const blocks = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)];
  return blocks.filter(([, sel]) => sel!.split(",").map((s) => s.trim()).includes(selector)).map(([, , body]) => body!).join(";");
};

test("REQ-NFR-270 every focusable control shows a visible focus ring", () => {
  expect(declarations(":focus-visible")).toContain("outline: 2px solid var(--accent)");
});

test("REQ-NFR-280 forced colors keep pressed, selected and current states and control edges", () => {
  const forced = css.slice(css.indexOf("@media (forced-colors: active)"));
  expect(forced).toContain("button.icon, .primary { border: 1px solid ButtonText; }");
  expect(forced).toMatch(/button\.icon\[aria-pressed="true"\][^{]*\{ outline: 2px solid/);
  expect(forced).toMatch(/\.sidebar \.thumb\[aria-current\][^{]*\{ outline: 2px solid/);
});

test("REQ-NFR-320 toolbar, ribbon tabs and thumbnail sidebar fit a 320 px window", () => {
  expect(declarations(".toolbar")).toContain("flex-wrap: wrap");
  expect(declarations(".ribbon-tabs")).toContain("flex-wrap: wrap");
  expect(declarations(".sidebar")).toContain("width: min(240px, 40vw)");
});

test("sidebar tab bar and close button keep one position across panels", () => {
  expect(declarations(".sidebar")).toContain("scrollbar-gutter: stable");
  expect(declarations(".sidebar.outline-panel .sidebar-head")).not.toContain("padding");
});

test("REQ-NFR-380 reduced motion removes animation and transition durations", () => {
  expect(css).toContain("@media (prefers-reduced-motion: reduce) {");
  expect(css).toContain("animation-duration: 0.01ms !important");
  expect(css).toContain("transition-duration: 0.01ms !important");
});

test.each([".tab .x", ".annot-delete", ".textmenu button", ".ribbon-tabs button", ".menubar > .menu > button", ".menu-items button", ".tab-menu button", ".recent button"])(
  "REQ-NFR-290 pointer target %s is at least 24 by 24 CSS pixels",
  (selector) => {
    const body = declarations(selector);
    expect(body).toContain("min-width: 24px");
    expect(body).toContain("min-height: 24px");
  },
);

test("REQ-CFG-200 the dialog header stays at the top of a scrolling dialog and the close button is a 28 px target", () => {
  expect(declarations(".metabox > *")).toContain("max-height: 90vh");
  expect(declarations(".metabox > *")).toContain("overflow: auto");
  expect(declarations(".dialog-header")).toContain("position: sticky");
  expect(declarations(".dialog-header")).toContain("top: 0");
  expect(declarations(".dialog-close")).toContain("width: 28px");
  expect(declarations(".dialog-close")).toContain("height: 28px");
  expect(declarations(".dialog-close:focus-visible")).toContain("outline: 2px solid var(--accent)");
});
