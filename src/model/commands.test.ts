import { expect, test } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { commands, defaultToolbar, ribbonStep, ribbonTabs } from "./commands";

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

test("REQ-VIW-360 print has a toolbar button and mod+p", () => {
  expect(commands.print?.keys).toContain("mod+p");
  expect(defaultToolbar.flat()).toContain("print");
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
