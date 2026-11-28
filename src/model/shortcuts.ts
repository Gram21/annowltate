import { commands } from "./commands";

export type KeyEventLike = { key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean };

const bindings: Record<string, string> = Object.fromEntries(
  Object.values(commands).flatMap((c) => (c.keys ?? []).map((k) => [k, c.id])),
);

export function commandFor(e: KeyEventLike, mac: boolean): string | undefined {
  if (e.ctrlKey && e.key === "Tab") return e.shiftKey ? "prevTab" : "nextTab";
  if (e.altKey || !(mac ? e.metaKey : e.ctrlKey)) return undefined;
  const key = e.key.toLowerCase();
  const shift = e.shiftKey && key !== "+" ? "shift+" : "";
  return bindings[`mod+${shift}${key}`];
}
