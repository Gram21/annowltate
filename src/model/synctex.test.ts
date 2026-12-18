import { expect, test } from "vitest";
import { editorPresets, isInverseClick, noticeKey, parseEditor, presetOf } from "./synctex";

test("REQ-SYN-110 known codes have their own notice, others share one", () => {
  expect(noticeKey("synctex.missing")).toBe("synctex.missing");
  expect(noticeKey("synctex.invalid")).toBe("synctex.invalid");
  expect(noticeKey("file.unreadable")).toBe("synctex.other");
});

test("REQ-SYN-50 Cmd on macOS and Ctrl elsewhere start inverse search", () => {
  expect(isInverseClick({ ctrlKey: false, metaKey: true }, true)).toBe(true);
  expect(isInverseClick({ ctrlKey: true, metaKey: false }, true)).toBe(false);
  expect(isInverseClick({ ctrlKey: true, metaKey: false }, false)).toBe(true);
  expect(isInverseClick({ ctrlKey: false, metaKey: false }, false)).toBe(false);
});

test("REQ-SYN-70 presets give the documented VS Code, TeXstudio, and Zed commands", () => {
  expect(editorPresets.vscode).toEqual(["code", "--goto", "%f:%l:%c"]);
  expect(editorPresets.texstudio).toEqual(["texstudio", "%f", "--line", "%l:%c"]);
  expect(editorPresets.zed).toEqual(["zed", "%f:%l:%c"]);
});

test("REQ-SYN-70 a stored command shows its preset, any other command shows custom", () => {
  expect(presetOf(editorPresets.emacs)).toBe("emacs");
  expect(presetOf(["nvim", "+%l", "%f"])).toBe("custom");
  expect(presetOf([])).toBe("custom");
});

test("REQ-SYN-70 editor text has one argument per line and no blank lines", () => {
  expect(parseEditor(" code \n\n--goto\n%f:%l:%c\n")).toEqual(["code", "--goto", "%f:%l:%c"]);
});
