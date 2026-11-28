export type KeyEventLike = { key: string; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean };

const bindings: Record<string, string> = {
  "mod+o": "open",
  "mod+w": "closeTab",
  "mod+=": "zoomIn",
  "mod++": "zoomIn",
  "mod+-": "zoomOut",
};

export function commandFor(e: KeyEventLike, mac: boolean): string | undefined {
  if (e.ctrlKey && e.key === "Tab") return e.shiftKey ? "prevTab" : "nextTab";
  if (e.altKey || !(mac ? e.metaKey : e.ctrlKey)) return undefined;
  const key = e.key.toLowerCase();
  const shift = e.shiftKey && key !== "+" ? "shift+" : "";
  return bindings[`mod+${shift}${key}`];
}
