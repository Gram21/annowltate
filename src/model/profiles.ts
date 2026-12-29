import { z } from "zod";
import { HEX_COLOR_RE, hexToRgbOr } from "./color";
import { commands, defaultMenu, separator, defaultToolbar, ribbonTabs } from "./commands";

export type Profile = {
  name: string;
  toolbar: string[][];
  shortcuts: Record<string, string[]>;
  ribbon?: Record<string, string[][]>;
  menu?: Record<string, string[]>;
};
export type Settings = { active: string; custom: Profile[]; coverPage: boolean; minimap?: boolean; commentOnMark?: boolean; update_check: boolean; skippedVersion?: string; redactFill: string; markColors?: Partial<Record<"highlight" | "underline" | "strikeout", [number, number, number]>> };
export type Bindings = Record<string, string>;

const widgets = ["@page", "@zoom"];
const known = (id: string) => Object.hasOwn(commands, id) || widgets.includes(id) || id === separator;

export const defaultShortcuts: Record<string, string[]> = Object.fromEntries(
  Object.values(commands).filter((c) => c.keys).map((c) => [c.id, c.keys!]),
);
export const defaultRibbon: Record<string, string[][]> = Object.fromEntries(ribbonTabs.map((r) => [r.id, r.groups]));

const rgb = z.tuple([z.number().int().min(0).max(255), z.number().int().min(0).max(255), z.number().int().min(0).max(255)]);

const Schema = z.object({
  name: z.string().trim().min(1).max(40),
  toolbar: z.array(z.array(z.string())),
  shortcuts: z.record(z.string(), z.array(z.string().min(1))),
  ribbon: z.record(z.string(), z.array(z.array(z.string()))).optional(),
  menu: z.record(z.string(), z.array(z.string())).optional(),
}).strict();

export function shortcutConflicts(p: Profile): { key: string; ids: string[] }[] {
  const owners = new Map<string, string[]>();
  for (const [id, keys] of Object.entries(p.shortcuts)) for (const key of keys) owners.set(key, [...(owners.get(key) ?? []), id]);
  return [...owners].filter(([, ids]) => ids.length > 1).map(([key, ids]) => ({ key, ids }));
}

// REQ-CFG-160
export function validateProfile(input: unknown): Profile {
  const p = Schema.parse(input);
  const unknownCommand = [...p.toolbar.flat(), ...Object.values(p.ribbon ?? {}).flat(2), ...Object.values(p.menu ?? {}).flat(), ...Object.keys(p.shortcuts)].find((id) => !known(id));
  if (unknownCommand !== undefined) throw new Error(`unknown command: ${unknownCommand}`);
  const unknownMenu = Object.keys(p.menu ?? {}).find((m) => !Object.hasOwn(defaultMenu, m));
  if (unknownMenu !== undefined) throw new Error(`unknown menu: ${unknownMenu}`);
  const unknownTab = Object.keys(p.ribbon ?? {}).find((t) => !Object.hasOwn(defaultRibbon, t));
  if (unknownTab !== undefined) throw new Error(`unknown ribbon tab: ${unknownTab}`);
  if (shortcutConflicts(p).length > 0) throw new Error("shortcut assigned twice");
  return p;
}

export function shortcutOf(e: { key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean }, mac: boolean): string | undefined {
  if (["Shift", "Control", "Meta", "Alt"].includes(e.key) || e.altKey || !(mac ? e.metaKey : e.ctrlKey)) return undefined;
  const key = e.key.toLowerCase();
  return `mod+${e.shiftKey && key !== "+" ? "shift+" : ""}${key}`;
}

export type Groups = string[][];
// REQ-CFG-100
export const moveIn = (groups: Groups, g: number, i: number, delta: number): Groups =>
  groups.map((row, k) => {
    const j = i + delta;
    if (k !== g || j < 0 || j >= row.length) return row;
    const next = [...row];
    [next[i], next[j]] = [next[j]!, next[i]!];
    return next;
  });
// REQ-CFG-100
export const removeIn = (groups: Groups, g: number, i: number): Groups => groups.map((row, k) => (k === g ? row.filter((_, n) => n !== i) : row));
// REQ-CFG-100
export const addIn = (groups: Groups, g: number, id: string): Groups => groups.map((row, k) => (k === g ? [...row, id] : row));

const annotateToolbar = [
  ["open", "save", "file.print"],
  ["undo", "redo"],
  ["select", "highlight", "underline", "strikeout"],
  ["rect", "ellipse", "line", "arrow", "ink", "note", "freetext", "eraser"],
  ["prevPage", "@page", "nextPage"],
  ["zoomOut", "@zoom", "zoomIn"],
];

const editToolbar = [
  ["open", "save", "file.print"],
  ["undo", "redo"],
  ["rotateCcw", "rotateCw", "deletePage", "movePageUp", "movePageDown", "movePageTo"],
  ["insertBlank", "insertPages", "mergeFiles", "extractPages", "splitDoc", "splitEvery"],
  ["prevPage", "@page", "nextPage"],
  ["zoomOut", "@zoom", "zoomIn"],
];

export const builtins: Profile[] = [
  { name: "Reader", toolbar: defaultToolbar, shortcuts: defaultShortcuts },
  { name: "Annotate", toolbar: annotateToolbar, shortcuts: defaultShortcuts },
  { name: "Edit", toolbar: editToolbar, shortcuts: defaultShortcuts },
];

export const hexToRgb = (hex: string): [number, number, number] => hexToRgbOr(hex, [0, 0, 0]);

export const SETTLE_MIN = 100;
export const SETTLE_MAX = 5000;
export const SETTLE_DEFAULT = 300;
export const clampSettle = (ms: number): number => Math.min(SETTLE_MAX, Math.max(SETTLE_MIN, Math.round(ms) || SETTLE_DEFAULT));

export const defaultSettings = (): Settings => ({ active: "Reader", custom: [], coverPage: false, minimap: false, commentOnMark: true, update_check: true, redactFill: "#000000", markColors: {} });

export const isBuiltin = (name: string) => builtins.some((p) => p.name === name);

export const allProfiles = (s: Settings): Profile[] => [...builtins, ...s.custom];

export const activeProfile = (s: Settings): Profile => allProfiles(s).find((p) => p.name === s.active) ?? builtins[0]!;

export function bindingsOf(p: Profile): Bindings {
  return Object.fromEntries(Object.entries(p.shortcuts).flatMap(([id, keys]) => keys.map((k) => [k, id])));
}

export function saveProfile(s: Settings, p: Profile): Settings {
  if (isBuiltin(p.name)) throw new Error("built-in profile is read-only");
  const exists = s.custom.some((c) => c.name === p.name);
  return { ...s, custom: exists ? s.custom.map((c) => (c.name === p.name ? p : c)) : [...s.custom, p] };
}

export function copyProfile(s: Settings, from: string, name: string): Settings {
  const source = allProfiles(s).find((p) => p.name === from);
  if (!source) throw new Error("unknown profile");
  if (allProfiles(s).some((p) => p.name === name)) throw new Error("profile name taken");
  return saveProfile(s, validateProfile({ ...source, name }));
}

export function deleteProfile(s: Settings, name: string): Settings {
  if (isBuiltin(name)) throw new Error("built-in profile is read-only");
  return { ...s, active: s.active === name ? "Reader" : s.active, custom: s.custom.filter((c) => c.name !== name) };
}

// REQ-CFG-130
export function setActive(s: Settings, name: string): Settings {
  if (!allProfiles(s).some((p) => p.name === name)) throw new Error("unknown profile");
  return { ...s, active: name };
}

export const exportProfile = (p: Profile) => JSON.stringify(p, null, 2);

function tidy(ids: string[]): string[] {
  const out: string[] = [];
  for (const id of ids) {
    if (id === separator && (out.length === 0 || out[out.length - 1] === separator)) continue;
    out.push(id);
  }
  if (out[out.length - 1] === separator) out.pop();
  return out;
}

// REQ-CFG-110
export const menuOf = (p: Profile): [string, string[]][] =>
  Object.keys(defaultMenu)
    .map((m): [string, string[]] => [m, tidy((p.menu?.[m] ?? defaultMenu[m]!).filter((id) => id === separator || Object.hasOwn(commands, id)))])
    .filter(([, items]) => items.some((id) => id !== separator));

export function importProfile(s: Settings, json: string): Settings {
  const p = validateProfile(JSON.parse(json));
  if (isBuiltin(p.name)) throw new Error("built-in profile is read-only");
  return saveProfile(s, p);
}

const renamed: Record<string, string> = { print: "file.print", closeTab: "tab.close", reopenTab: "tab.reopenClosed", nextTab: "tab.next", prevTab: "tab.prev" };
const rename = (id: string) => renamed[id] ?? id;
const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const mapGroup = (g: unknown) => (Array.isArray(g) ? g.map((id) => (typeof id === "string" ? rename(id) : id)) : g);

function migrate(c: unknown): unknown {
  if (!isRecord(c) || !Array.isArray(c.toolbar) || !isRecord(c.shortcuts)) return c;
  const next: Record<string, unknown> = {
    ...c,
    toolbar: c.toolbar.map(mapGroup),
    shortcuts: Object.fromEntries(Object.entries(c.shortcuts).map(([id, keys]) => [rename(id), keys])),
  };
  if (isRecord(c.ribbon)) {
    next.ribbon = Object.fromEntries(
      Object.entries(c.ribbon).map(([tab, groups]) => [tab, Array.isArray(groups) ? groups.map(mapGroup) : groups]),
    );
  }
  if (isRecord(c.menu)) {
    next.menu = Object.fromEntries(
      Object.entries(c.menu).map(([menu, items]) => [menu, mapGroup(items)]),
    );
  }
  return next;
}

export function parseSettings(raw: string | null): Settings {
  if (raw === null) return defaultSettings();
  try {
    const data = z.object({ active: z.string(), custom: z.array(z.unknown()), coverPage: z.boolean().default(false), minimap: z.boolean().default(false), commentOnMark: z.boolean().default(true), update_check: z.boolean().default(true), skippedVersion: z.string().optional().catch(undefined), redactFill: z.string().regex(HEX_COLOR_RE).catch("#000000"), markColors: z.object({ highlight: rgb, underline: rgb, strikeout: rgb }).partial().catch({}) }).parse(JSON.parse(raw));
    const custom = data.custom.flatMap((c) => {
      try {
        const p = validateProfile(migrate(c));
        return isBuiltin(p.name) ? [] : [p];
      } catch {
        return [];
      }
    });
    const s = { active: data.active, custom, coverPage: data.coverPage, minimap: data.minimap, commentOnMark: data.commentOnMark, update_check: data.update_check, ...(data.skippedVersion ? { skippedVersion: data.skippedVersion } : {}), redactFill: data.redactFill, markColors: data.markColors };
    return allProfiles(s).some((p) => p.name === s.active) ? s : { ...s, active: "Reader" };
  } catch {
    return defaultSettings();
  }
}
