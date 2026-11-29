import { expect, test } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { commands, defaultToolbar } from "./commands";

test("every command has labels in all locales and a unique shortcut", () => {
  const all = Object.values(commands);
  for (const c of all) {
    expect(en).toHaveProperty(c.label);
    expect(de).toHaveProperty(c.label);
  }
  const keys = all.flatMap((c) => c.keys ?? []);
  expect(new Set(keys).size).toBe(keys.length);
  for (const id of defaultToolbar.flat().filter((i) => !i.startsWith("@"))) expect(commands[id]).toBeDefined();
});

test("REQ-VIW-360 print has a toolbar button and mod+p", () => {
  expect(commands.print?.keys).toContain("mod+p");
  expect(defaultToolbar.flat()).toContain("print");
});
