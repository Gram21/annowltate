import en from "../locales/en.json";
import type { Key } from "./i18n";

export const noticeKey = (code: string): Key => (code in en ? (code as Key) : "synctex.other");

export const isInverseClick = (e: { ctrlKey: boolean; metaKey: boolean }, mac: boolean) => (mac ? e.metaKey : e.ctrlKey);

export const editorPresets = {
  vscode: ["code", "--goto", "%f:%l:%c"],
  texstudio: ["texstudio", "%f", "--line", "%l:%c"],
  zed: ["zed", "%f:%l:%c"],
  vim: ["vim", "+%l", "%f"],
  emacs: ["emacsclient", "-n", "+%l:%c", "%f"],
} as const;

export type EditorPreset = keyof typeof editorPresets | "custom";

export const presetOf = (argv: readonly string[]): EditorPreset =>
  (Object.keys(editorPresets) as (keyof typeof editorPresets)[]).find((k) => JSON.stringify(editorPresets[k]) === JSON.stringify(argv)) ?? "custom";

export const parseEditor = (text: string): string[] => text.split("\n").map((line) => line.trim()).filter((line) => line !== "");
