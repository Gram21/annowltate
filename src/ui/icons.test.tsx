import { expect, test } from "vitest";
import { commands, ribbonTabs } from "../model/commands";
import { builtins } from "../model/profiles";
import { paths } from "./icons";

test("REQ-CFG-100 no two commands draw the same icon", () => {
  const byPath = new Map<string, string[]>();
  for (const c of Object.values(commands).filter((c) => c.icon)) {
    expect(paths, c.id).toHaveProperty([c.icon!]);
    byPath.set(paths[c.icon!]!, [...(byPath.get(paths[c.icon!]!) ?? []), c.id]);
  }
  expect([...byPath.values()].filter((ids) => ids.length > 1)).toEqual([]);
});

test("REQ-CFG-100 every built-in toolbar and ribbon button has its own icon", () => {
  const ids = [...builtins.flatMap((p) => p.toolbar.flat()), ...ribbonTabs.flatMap((r) => r.groups.flat())];
  for (const id of ids.filter((i) => !i.startsWith("@") && i !== "viewMode")) expect(commands[id]?.icon, id).toBeDefined();
});

test("REQ-CFG-100 every command the user can add to a toolbar has an icon", () => {
  for (const c of Object.values(commands).filter((c) => c.id !== "viewMode")) expect(c.icon, c.id).toBeDefined();
});

test("REQ-CFG-10 the theme button has a distinct icon for each theme", () => {
  const drawn = (["system", "light", "dark"] as const).map((t) => paths[`theme.${t}`]);
  expect(drawn.every(Boolean)).toBe(true);
  expect(new Set(drawn).size).toBe(3);
});
