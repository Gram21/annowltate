import { expect, test } from "vitest";
import { openReasonKey } from "./open";

test("REQ-VIW-80 an open error code maps to its reason text", () => {
  expect(openReasonKey("file.unreadable")).toBe("open.file.unreadable");
  expect(openReasonKey("pdf.invalid")).toBe("open.pdf.invalid");
  expect(openReasonKey("file.watch_failed")).toBe("open.file.watch_failed");
});

test("REQ-VIW-80 an unknown open error code falls back to a generic reason", () => {
  expect(openReasonKey("dialog.failed")).toBe("open.other");
});
