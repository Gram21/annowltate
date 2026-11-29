import { commands } from "./commands";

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
