import { expect, test } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { commands, defaultMenu, separator, defaultToolbar, ribbonStep, ribbonTabs } from "./commands";

test("REQ-NFR-210 arrow keys, Home and End move between ribbon tabs and wrap", () => {
  const [first, second] = ribbonTabs.map((r) => r.id);
  const last = ribbonTabs[ribbonTabs.length - 1]!.id;
  expect(ribbonStep(first!, "ArrowRight")).toBe(second);
  expect(ribbonStep(first!, "ArrowLeft")).toBe(last);
  expect(ribbonStep(last, "ArrowRight")).toBe(first);
  expect(ribbonStep(second!, "End")).toBe(last);
  expect(ribbonStep(last, "Home")).toBe(first);
  expect(ribbonStep(first!, "Enter")).toBeUndefined();
});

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

test("REQ-TAB-45 mod+w is the shortcut for closing the active tab", () => {
  expect(commands["tab.close"]?.keys).toContain("mod+w");
});

test("REQ-VIW-360 print has a toolbar button and mod+p", () => {
  expect(commands["file.print"]?.keys).toContain("mod+p");
  expect(defaultToolbar.flat()).toContain("file.print");
});

test("REQ-CFG-125 tab, group, print and synctex commands are registered", () => {
  const ids = [
    "tab.new", "tab.close", "tab.reopenClosed", "tab.next", "tab.prev", "tab.pin", "tab.moveToGroup",
    "group.new", "group.rename", "group.setColor", "group.collapse", "file.print", "file.printSelection",
    "synctex.inverseAtCursor", "synctex.setEditor",
  ];
  for (const id of ids) expect(commands[id], id).toBeDefined();
});

test("REQ-CFG-110 every default menu entry is a known command", () => {
  for (const items of Object.values(defaultMenu)) for (const id of items.filter((i) => i !== separator)) expect(commands[id], id).toBeDefined();
});

test("ribbon tabs list known commands and have labels", () => {
  for (const r of ribbonTabs) {
    expect(en).toHaveProperty(r.label);
    expect(de).toHaveProperty(r.label);
    for (const id of r.groups.flat()) expect(commands[id]).toBeDefined();
  }
  expect(ribbonTabs.map((r) => r.id)).toEqual(expect.arrayContaining(["annotate", "organize", "sign"]));
});

test("REQ-PDA-10 REQ-PDA-20 PDF/A check and convert sit in the organize tab", () => {
  const organize = ribbonTabs.find((r) => r.id === "organize")!.groups.flat();
  expect(organize).toEqual(expect.arrayContaining(["pdfaCheck", "pdfaConvert"]));
});

test("REQ-FRM-70 REQ-FRM-80 reset and flatten sit in the forms ribbon tab", () => {
  const forms = ribbonTabs.find((r) => r.id === "forms")!.groups.flat();
  expect(forms).toEqual(expect.arrayContaining(["form.reset", "form.flatten"]));
  expect(commands["form.flatten"]?.keys).toBeUndefined();
});
