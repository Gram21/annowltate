import { commands } from "./commands";
import type { Profile } from "./profiles";

export type KeyEventLike = { key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean };

const defaultBindings: Record<string, string> = Object.fromEntries(
  Object.values(commands).flatMap((c) => (c.keys ?? []).map((k) => [k, c.id])),
);

export function commandFor(e: KeyEventLike, mac: boolean, bindings: Record<string, string> = defaultBindings): string | undefined {
  if (e.ctrlKey && e.key === "Tab") return e.shiftKey ? "tab.prev" : "tab.next";
  if (e.altKey || !(mac ? e.metaKey : e.ctrlKey)) return undefined;
  const key = e.key.toLowerCase();
  const shift = e.shiftKey && key !== "+" ? "shift+" : "";
  return bindings[`mod+${shift}${key}`];
}

export const isMac = () => /Mac/i.test(navigator.platform);

const keyNames: Record<string, string> = { arrowup: "Up", arrowdown: "Down", arrowleft: "Left", arrowright: "Right" };

export function shortcutText(key: string, mac: boolean): string {
  const mod = key.startsWith("mod+") ? (mac ? "Cmd+" : "Ctrl+") : "";
  const rest = key.slice(mod ? 4 : 0);
  const shift = rest.startsWith("shift+") ? "Shift+" : "";
  const name = rest.slice(shift.length);
  return mod + shift + (keyNames[name] ?? name.toUpperCase());
}

export function shortcutLabel(p: Profile, id: string, mac: boolean): string | undefined {
  const key = p.shortcuts[id]?.[0];
  return key === undefined ? undefined : shortcutText(key, mac);
}
