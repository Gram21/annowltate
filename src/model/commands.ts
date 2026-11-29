import type { Key } from "./i18n";

export type Command = { id: string; label: Key; icon?: string; keys?: string[] };

const list: Command[] = [
  { id: "open", label: "cmd.open", icon: "open", keys: ["mod+o"] },
  { id: "save", label: "cmd.save", icon: "save", keys: ["mod+s"] },
  { id: "saveAs", label: "cmd.saveAs", keys: ["mod+shift+s"] },
  { id: "print", label: "cmd.print", icon: "print", keys: ["mod+p"] },
  { id: "closeTab", label: "cmd.closeTab", keys: ["mod+w"] },
  { id: "reopenTab", label: "cmd.reopenTab", keys: ["mod+shift+t"] },
  { id: "zoomIn", label: "cmd.zoomIn", icon: "plus", keys: ["mod+=", "mod++"] },
  { id: "zoomOut", label: "cmd.zoomOut", icon: "minus", keys: ["mod+-"] },
  { id: "fitWidth", label: "cmd.fitWidth", keys: ["mod+shift+w"] },
  { id: "fitPage", label: "cmd.fitPage", keys: ["mod+shift+f"] },
  { id: "viewMode", label: "cmd.viewMode", icon: "view" },
  { id: "prevPage", label: "cmd.prevPage", icon: "up", keys: ["mod+arrowup"] },
  { id: "nextPage", label: "cmd.nextPage", icon: "down", keys: ["mod+arrowdown"] },
  { id: "firstPage", label: "cmd.firstPage", keys: ["mod+shift+arrowup"] },
  { id: "lastPage", label: "cmd.lastPage", keys: ["mod+shift+arrowdown"] },
  { id: "back", label: "cmd.back", icon: "back", keys: ["mod+["] },
  { id: "forward", label: "cmd.forward", icon: "forward", keys: ["mod+]"] },
  { id: "undo", label: "cmd.undo", icon: "undo", keys: ["mod+z"] },
  { id: "redo", label: "cmd.redo", icon: "redo", keys: ["mod+shift+z", "mod+y"] },
  { id: "select", label: "cmd.select", icon: "select", keys: ["mod+shift+c"] },
  { id: "highlight", label: "cmd.highlight", icon: "highlight", keys: ["mod+shift+h"] },
  { id: "underline", label: "cmd.underline", icon: "underline" },
  { id: "strikeout", label: "cmd.strikeout", icon: "strikeout" },
  { id: "metadata", label: "cmd.metadata", icon: "info" },
  { id: "ocr", label: "cmd.ocr", icon: "ocr" },
  { id: "redact", label: "cmd.redact", icon: "redact" },
  { id: "pdfaCheck", label: "cmd.pdfaCheck", icon: "pdfaCheck" },
  { id: "pdfaConvert", label: "cmd.pdfaConvert", icon: "pdfaConvert" },
  { id: "move", label: "cmd.move", icon: "move" },
  { id: "resize", label: "cmd.resize", icon: "resize" },
  { id: "eraser", label: "cmd.eraser", icon: "eraser" },
  { id: "style", label: "cmd.style", icon: "style" },
  { id: "rect", label: "cmd.rect", icon: "rect" },
  { id: "ellipse", label: "cmd.ellipse", icon: "ellipse" },
  { id: "line", label: "cmd.line", icon: "line" },
  { id: "arrow", label: "cmd.arrow", icon: "arrow" },
  { id: "ink", label: "cmd.ink", icon: "ink" },
  { id: "note", label: "cmd.note", icon: "note" },
  { id: "freetext", label: "cmd.freetext", icon: "freetext" },
  { id: "rotateCw", label: "cmd.rotateCw", icon: "rotateCw", keys: ["mod+shift+r"] },
  { id: "rotateCcw", label: "cmd.rotateCcw", icon: "rotateCcw", keys: ["mod+shift+e"] },
  { id: "deletePage", label: "cmd.deletePage", icon: "trash" },
  { id: "movePageUp", label: "cmd.movePageUp", icon: "up" },
  { id: "movePageDown", label: "cmd.movePageDown", icon: "down" },
  { id: "insertBlank", label: "cmd.insertBlank", icon: "plus" },
  { id: "insertPages", label: "cmd.insertPages", icon: "open" },
  { id: "mergeFiles", label: "cmd.mergeFiles", icon: "merge" },
  { id: "extractPages", label: "cmd.extractPages", icon: "extract" },
  { id: "splitDoc", label: "cmd.splitDoc", icon: "split" },
  { id: "outline", label: "cmd.outline", icon: "outline" },
  { id: "annotations", label: "cmd.annotations", icon: "note" },
  { id: "find", label: "cmd.find", icon: "search", keys: ["mod+f"] },
  { id: "findNext", label: "cmd.findNext", keys: ["mod+g"] },
  { id: "findPrev", label: "cmd.findPrev", keys: ["mod+shift+g"] },
  { id: "theme", label: "cmd.theme", icon: "theme" },
  { id: "sidebar", label: "cmd.sidebar", icon: "sidebar", keys: ["mod+b"] },
  { id: "nextTab", label: "cmd.nextTab" },
  { id: "prevTab", label: "cmd.prevTab" },
  { id: "settings", label: "cmd.settings" },
  { id: "settings.reset", label: "cmd.settingsReset" },
];

export const commands: Record<string, Command> = Object.fromEntries(list.map((c) => [c.id, c]));

export const defaultToolbar: string[][] = [
  ["open", "save", "print", "sidebar", "outline", "annotations"],
  ["back", "forward"],
  ["prevPage", "@page", "nextPage"],
  ["zoomOut", "@zoom", "zoomIn"],
  ["undo", "redo"],
  ["find", "viewMode"],
  ["theme"],
];

export type RibbonTab = { id: string; label: string; groups: string[][] };

export const ribbonTabs: RibbonTab[] = [
  { id: "annotate", label: "ribbon.annotate", groups: [["select", "highlight", "underline", "strikeout"], ["rect", "ellipse", "line", "arrow", "ink", "note", "freetext"], ["move", "resize", "eraser", "style"]] },
  {
    id: "organize",
    label: "ribbon.organize",
    groups: [
      ["rotateCcw", "rotateCw", "deletePage"],
      ["movePageUp", "movePageDown"],
      ["insertBlank", "insertPages", "mergeFiles"],
      ["extractPages", "splitDoc"],
      ["metadata", "redact"],
      ["ocr"],
      ["pdfaCheck", "pdfaConvert"],
    ],
  },
  { id: "forms", label: "ribbon.forms", groups: [] },
  { id: "sign", label: "ribbon.sign", groups: [] },
];

export function ribbonStep(current: string, key: string): string | undefined {
  const ids = ribbonTabs.map((r) => r.id);
  const at = ids.indexOf(current);
  if (key === "Home") return ids[0];
  if (key === "End") return ids[ids.length - 1];
  if (key === "ArrowRight") return ids[(at + 1) % ids.length];
  if (key === "ArrowLeft") return ids[(at - 1 + ids.length) % ids.length];
  return undefined;
}
