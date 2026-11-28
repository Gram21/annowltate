import type { Key } from "./i18n";

export type Command = { id: string; label: Key; icon?: string; keys?: string[] };

const list: Command[] = [
  { id: "open", label: "cmd.open", keys: ["mod+o"] },
  { id: "closeTab", label: "cmd.closeTab", keys: ["mod+w"] },
  { id: "zoomIn", label: "cmd.zoomIn", icon: "+", keys: ["mod+=", "mod++"] },
  { id: "zoomOut", label: "cmd.zoomOut", icon: "−", keys: ["mod+-"] },
  { id: "viewMode", label: "cmd.viewMode", icon: "▦" },
  { id: "prevPage", label: "cmd.prevPage", icon: "‹", keys: ["mod+arrowup"] },
  { id: "nextPage", label: "cmd.nextPage", icon: "›", keys: ["mod+arrowdown"] },
  { id: "theme", label: "cmd.theme", icon: "◐" },
  { id: "nextTab", label: "cmd.nextTab" },
  { id: "prevTab", label: "cmd.prevTab" },
];

export const commands: Record<string, Command> = Object.fromEntries(list.map((c) => [c.id, c]));

export const defaultToolbar: string[] = ["open", "zoomOut", "zoomIn", "prevPage", "nextPage", "viewMode", "theme"];
