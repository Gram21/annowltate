import type { Key } from "./i18n";

export type Command = { id: string; label: Key; icon?: string; keys?: string[] };

const list: Command[] = [
  { id: "open", label: "cmd.open", icon: "open", keys: ["mod+o"] },
  { id: "save", label: "cmd.save", icon: "save", keys: ["mod+s"] },
  { id: "saveAs", label: "cmd.saveAs", icon: "saveAs", keys: ["mod+shift+s"] },
  { id: "file.print", label: "cmd.print", icon: "print", keys: ["mod+p"] },
  { id: "file.printSelection", label: "cmd.printSelection", icon: "printSelection" },
  { id: "session.restore", label: "cmd.sessionRestore", icon: "sessionRestore" },
  { id: "window.new", label: "cmd.windowNew", icon: "windowNew", keys: ["mod+shift+n"] },
  { id: "tab.new", label: "cmd.tabNew", icon: "plus" },
  { id: "tab.close", label: "cmd.closeTab", icon: "tabClose", keys: ["mod+w"] },
  { id: "tab.reopenClosed", label: "cmd.reopenTab", icon: "tabReopen", keys: ["mod+shift+t"] },
  { id: "tab.pin", label: "cmd.tabPin", icon: "tabPin" },
  { id: "tab.detach", label: "cmd.tabDetach", icon: "tabDetach" },
  { id: "tab.moveToGroup", label: "cmd.tabMoveToGroup", icon: "tabMoveToGroup" },
  { id: "group.new", label: "cmd.groupNew", icon: "groupNew" },
  { id: "group.rename", label: "cmd.groupRename", icon: "groupRename" },
  { id: "group.setColor", label: "cmd.groupSetColor", icon: "groupColor" },
  { id: "group.collapse", label: "cmd.groupCollapse", icon: "groupCollapse" },
  { id: "group.saveClose", label: "cmd.groupSaveClose", icon: "groupSaveClose" },
  { id: "group.openSaved", label: "cmd.groupOpenSaved", icon: "groupOpenSaved" },
  { id: "synctex.inverseAtCursor", label: "cmd.synctexInverse", icon: "synctexInverse" },
  { id: "synctex.setEditor", label: "cmd.synctexSetEditor", icon: "synctexEditor" },
  { id: "zoomIn", label: "cmd.zoomIn", icon: "zoomIn", keys: ["mod+=", "mod++"] },
  { id: "zoomOut", label: "cmd.zoomOut", icon: "zoomOut", keys: ["mod+-"] },
  { id: "fitWidth", label: "cmd.fitWidth", icon: "fitWidth", keys: ["mod+shift+w"] },
  { id: "fitPage", label: "cmd.fitPage", icon: "fitPage", keys: ["mod+shift+f"] },
  { id: "presentation", label: "cmd.presentation", icon: "presentation", keys: ["mod+shift+p"] },
  { id: "viewMode", label: "cmd.viewMode" },
  { id: "view.continuous", label: "view.continuous", icon: "view.continuous" },
  { id: "view.single", label: "view.single", icon: "view.single" },
  { id: "view.spread", label: "view.spread", icon: "view.spread" },
  { id: "view.grid", label: "view.grid", icon: "view.grid" },
  { id: "prevPage", label: "cmd.prevPage", icon: "up", keys: ["mod+arrowup"] },
  { id: "nextPage", label: "cmd.nextPage", icon: "down", keys: ["mod+arrowdown"] },
  { id: "firstPage", label: "cmd.firstPage", icon: "firstPage", keys: ["mod+shift+arrowup"] },
  { id: "lastPage", label: "cmd.lastPage", icon: "lastPage", keys: ["mod+shift+arrowdown"] },
  { id: "back", label: "cmd.back", icon: "back", keys: ["mod+["] },
  { id: "forward", label: "cmd.forward", icon: "forward", keys: ["mod+]"] },
  { id: "undo", label: "cmd.undo", icon: "undo", keys: ["mod+z"] },
  { id: "redo", label: "cmd.redo", icon: "redo", keys: ["mod+shift+z", "mod+y"] },
  { id: "select", label: "cmd.select", icon: "select", keys: ["mod+shift+c"] },
  { id: "highlight", label: "cmd.highlight", icon: "highlight", keys: ["mod+shift+h"] },
  { id: "underline", label: "cmd.underline", icon: "underline" },
  { id: "strikeout", label: "cmd.strikeout", icon: "strikeout" },
  { id: "metadata", label: "cmd.metadata", icon: "info" },
  { id: "doc.showXmp", label: "cmd.showXmp", icon: "xmp" },
  { id: "ocr", label: "cmd.ocr", icon: "ocr" },
  { id: "ocr.components", label: "cmd.ocrComponents", icon: "ocrComponents" },
  { id: "redact", label: "cmd.redact", icon: "redact" },
  { id: "redact.markText", label: "cmd.redactText", icon: "redactText" },
  { id: "redact.markMatches", label: "cmd.redactMatches", icon: "redactMatches" },
  { id: "redact.apply", label: "cmd.redactApply", icon: "redactApply" },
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
  { id: "movePageUp", label: "cmd.movePageUp", icon: "pageUp" },
  { id: "movePageDown", label: "cmd.movePageDown", icon: "pageDown" },
  { id: "insertBlank", label: "cmd.insertBlank", icon: "pageAdd" },
  { id: "insertPages", label: "cmd.insertPages", icon: "pageImport" },
  { id: "mergeFiles", label: "cmd.mergeFiles", icon: "merge" },
  { id: "extractPages", label: "cmd.extractPages", icon: "extract" },
  { id: "splitDoc", label: "cmd.splitDoc", icon: "split" },
  { id: "splitEvery", label: "cmd.splitEvery", icon: "splitEvery" },
  { id: "movePageTo", label: "cmd.movePageTo", icon: "pageTo" },
  { id: "form.reset", label: "cmd.formReset", icon: "formReset" },
  { id: "form.flatten", label: "cmd.formFlatten", icon: "flatten" },
  { id: "ribbon.sign", label: "ribbon.sign", icon: "sign" },
  { id: "outline", label: "cmd.outline", icon: "outline" },
  { id: "annotations", label: "cmd.annotations", icon: "annotations" },
  { id: "annot.exportMarkdown", label: "cmd.annotExportMarkdown", icon: "exportMarkdown" },
  { id: "copy", label: "cmd.copy", icon: "copy" },
  { id: "liveReload", label: "cmd.liveReload", icon: "liveReload" },
  { id: "find", label: "cmd.find", icon: "search", keys: ["mod+f"] },
  { id: "findNext", label: "cmd.findNext", icon: "findNext", keys: ["mod+g"] },
  { id: "findPrev", label: "cmd.findPrev", icon: "findPrev", keys: ["mod+shift+g"] },
  { id: "theme", label: "cmd.theme", icon: "theme.system" },
  { id: "view.invertPages", label: "cmd.invertPages", icon: "invertPages" },
  { id: "sidebar", label: "cmd.sidebar", icon: "sidebar", keys: ["mod+b"] },
  { id: "tab.next", label: "cmd.nextTab", icon: "tabNext" },
  { id: "tab.prev", label: "cmd.prevTab", icon: "tabPrev" },
  { id: "settings", label: "cmd.settings", icon: "settings", keys: ["mod+,"] },
  { id: "help.about", label: "cmd.about", icon: "about" },
  { id: "help.checkUpdates", label: "cmd.checkUpdates", icon: "checkUpdates" },
  { id: "settings.reset", label: "cmd.settingsReset", icon: "settingsReset" },
];

// REQ-CFG-125
export const commands: Record<string, Command> = Object.fromEntries(list.map((c) => [c.id, c]));

const docFree = new Set(["open", "window.new", "session.restore", "tab.new", "tab.close", "tab.reopenClosed", "group.openSaved", "mergeFiles", "ocr.components", "theme", "view.invertPages", "settings", "settings.reset", "synctex.setEditor", "help.about", "help.checkUpdates"]);
// REQ-CFG-65
export const needsDoc = (id: string) => !docFree.has(id);

export const defaultToolbar: string[][] = [
  ["open", "save", "file.print", "sidebar", "outline", "annotations"],
  ["back", "forward"],
  ["prevPage", "@page", "nextPage"],
  ["zoomOut", "@zoom", "zoomIn"],
  ["undo", "redo"],
  ["find", "viewMode"],
  ["theme"],
];

export const separator = "-";

export const defaultMenu: Record<string, string[]> = {
  file: ["open", "window.new", "session.restore", "-", "save", "saveAs", "annot.exportMarkdown", "-", "file.print", "file.printSelection"],
  edit: ["undo", "redo", "-", "copy", "-", "find", "findNext", "findPrev"],
  view: ["view.continuous", "view.single", "view.spread", "view.grid", "-", "presentation", "-", "zoomIn", "zoomOut", "-", "sidebar", "outline", "annotations", "-", "prevPage", "nextPage", "back", "forward", "-", "liveReload", "view.invertPages", "theme"],
  tab: ["tab.new", "tab.close", "tab.reopenClosed", "-", "tab.next", "tab.prev", "-", "tab.pin", "tab.detach", "tab.moveToGroup", "-", "group.new", "group.rename", "group.setColor", "group.collapse", "group.saveClose", "group.openSaved"],
  tools: ["ribbon.sign", "-", "metadata", "doc.showXmp", "-", "ocr", "ocr.components", "-", "pdfaCheck", "pdfaConvert", "-", "synctex.inverseAtCursor"],
  settings: ["settings", "synctex.setEditor", "-", "settings.reset"],
  help: ["help.about", "help.checkUpdates"],
};

export type RibbonTab ={ id: string; label: string; groups: string[][] };

export const ribbonTabs: RibbonTab[] = [
  { id: "annotate", label: "ribbon.annotate", groups: [["select", "highlight", "underline", "strikeout"], ["rect", "ellipse", "line", "arrow", "ink", "note", "freetext"], ["move", "resize", "eraser", "style"]] },
  {
    id: "organize",
    label: "ribbon.organize",
    groups: [
      ["rotateCcw", "rotateCw", "deletePage"],
      ["movePageUp", "movePageDown", "movePageTo"],
      ["insertBlank", "insertPages", "mergeFiles"],
      ["extractPages", "splitDoc", "splitEvery"],
      ["metadata"],
      ["ocr"],
      ["pdfaCheck", "pdfaConvert"],
    ],
  },
  { id: "redact", label: "ribbon.redact", groups: [["redact", "redact.markText", "redact.markMatches", "redact.apply"]] },
  { id: "forms", label: "ribbon.forms", groups: [["form.reset", "form.flatten"]] },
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
