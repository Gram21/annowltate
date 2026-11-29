import { expect, test } from "vitest";
import { isInverseClick, noticeKey } from "./synctex";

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
