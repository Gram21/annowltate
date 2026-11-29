import { z } from "zod";
import { commands, defaultToolbar } from "./commands";

export type Profile = { name: string; toolbar: string[][]; shortcuts: Record<string, string[]> };
export type Settings = { active: string; custom: Profile[] };
export type Bindings = Record<string, string>;

const widgets = ["@page", "@zoom"];
const known = (id: string) => Object.hasOwn(commands, id) || widgets.includes(id);

export const defaultShortcuts: Record<string, string[]> = Object.fromEntries(
  Object.values(commands).filter((c) => c.keys).map((c) => [c.id, c.keys!]),
);

const Schema = z.object({
  name: z.string().trim().min(1).max(40),
  toolbar: z.array(z.array(z.string())),
  shortcuts: z.record(z.string(), z.array(z.string().min(1))),
}).strict();

export function validateProfile(input: unknown): Profile {
  const p = Schema.parse(input);
  const unknownCommand = [...p.toolbar.flat(), ...Object.keys(p.shortcuts)].find((id) => !known(id));
  if (unknownCommand !== undefined) throw new Error(`unknown command: ${unknownCommand}`);
  const keys = Object.values(p.shortcuts).flat();
  if (new Set(keys).size !== keys.length) throw new Error("shortcut assigned twice");
  return p;
}

const annotateToolbar = [
  ["open", "save", "print"],
  ["undo", "redo"],
  ["select", "highlight", "underline", "strikeout"],
  ["rect", "ellipse", "line", "arrow", "ink", "note", "freetext", "eraser"],
  ["prevPage", "@page", "nextPage"],
  ["zoomOut", "@zoom", "zoomIn"],
];

const editToolbar = [
  ["open", "save", "print"],
  ["undo", "redo"],
  ["rotateCcw", "rotateCw", "deletePage", "movePageUp", "movePageDown"],
  ["insertBlank", "insertPages", "mergeFiles", "extractPages", "splitDoc"],
  ["prevPage", "@page", "nextPage"],
  ["zoomOut", "@zoom", "zoomIn"],
];

export const builtins: Profile[] = [
  { name: "Reader", toolbar: defaultToolbar, shortcuts: defaultShortcuts },
  { name: "Annotate", toolbar: annotateToolbar, shortcuts: defaultShortcuts },
  { name: "Edit", toolbar: editToolbar, shortcuts: defaultShortcuts },
];

export const defaultSettings = (): Settings => ({ active: "Reader", custom: [] });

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
  return { active: s.active === name ? "Reader" : s.active, custom: s.custom.filter((c) => c.name !== name) };
}

export function setActive(s: Settings, name: string): Settings {
  if (!allProfiles(s).some((p) => p.name === name)) throw new Error("unknown profile");
  return { ...s, active: name };
}

export const exportProfile = (p: Profile) => JSON.stringify(p, null, 2);

export function importProfile(s: Settings, json: string): Settings {
  const p = validateProfile(JSON.parse(json));
  if (isBuiltin(p.name)) throw new Error("built-in profile is read-only");
  return saveProfile(s, p);
}

export function parseSettings(raw: string | null): Settings {
  if (raw === null) return defaultSettings();
  try {
    const data = z.object({ active: z.string(), custom: z.array(z.unknown()) }).parse(JSON.parse(raw));
    const custom = data.custom.flatMap((c) => {
      try {
        const p = validateProfile(c);
        return isBuiltin(p.name) ? [] : [p];
      } catch {
        return [];
      }
    });
    const s = { active: data.active, custom };
    return allProfiles(s).some((p) => p.name === s.active) ? s : { ...s, active: "Reader" };
  } catch {
    return defaultSettings();
  }
}
