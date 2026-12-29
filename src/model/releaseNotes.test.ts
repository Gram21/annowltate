import { expect, test } from "vitest";
import { compareSemver, isVersionSkipped, parseNoteBlocks, parseNoteInline, parseSemver } from "./releaseNotes";

test("REQ-PLT-50 semver parsing and comparison handle numeric segments and prereleases", () => {
  expect(parseSemver("v0.10.2")).toEqual({ major: 0, minor: 10, patch: 2, pre: [] });
  expect(parseSemver("1.2.3-rc.2+build")).toEqual({ major: 1, minor: 2, patch: 3, pre: ["rc", 2] });
  expect(parseSemver("bad")).toBeNull();
  expect(compareSemver("0.10.0", "0.8.0")!).toBeGreaterThan(0);
  expect(compareSemver("0.8.0", "0.8.0")).toBe(0);
  expect(compareSemver("1.0.0", "1.0.0-rc.1")!).toBeGreaterThan(0);
  expect(compareSemver("1.0.0-rc.10", "1.0.0-rc.2")!).toBeGreaterThan(0);
  expect(compareSemver("bad", "1.0.0")).toBeNull();
});

test("REQ-PLT-50 isVersionSkipped suppresses the skipped version and older ones until a newer release", () => {
  expect(isVersionSkipped("0.8.0", undefined)).toBe(false);
  expect(isVersionSkipped("0.8.0", "")).toBe(false);
  expect(isVersionSkipped("0.8.0", "0.8.0")).toBe(true);
  expect(isVersionSkipped("v0.8.0", "0.8.0")).toBe(true);
  expect(isVersionSkipped("0.7.2", "0.8.0")).toBe(true);
  expect(isVersionSkipped("0.8.1", "0.8.0")).toBe(false);
  expect(isVersionSkipped("0.9.0", "0.8.0")).toBe(false);
  expect(isVersionSkipped("0.10.0", "0.9.0")).toBe(false);
  expect(isVersionSkipped("custom", "custom")).toBe(true);
  expect(isVersionSkipped("custom2", "custom")).toBe(false);
});

test("REQ-PLT-50 parseNoteBlocks parses headings, bullet lists and paragraphs", () => {
  const md = "### Added\r\n\r\n- Fast scroll\r\n* Homebrew cask\r\n\r\n### Fixed\r\n\r\nFixed crash.\r\nSecond line.";
  expect(parseNoteBlocks(md)).toEqual([
    { kind: "heading", text: "Added" },
    { kind: "list", items: ["Fast scroll", "Homebrew cask"] },
    { kind: "heading", text: "Fixed" },
    { kind: "paragraph", text: "Fixed crash. Second line." },
  ]);
});

test("REQ-PLT-50 parseNoteInline splits inline code spans safely", () => {
  expect(parseNoteInline("Update `zbus` to fix `RUSTSEC-2026-0724`.")).toEqual([
    { kind: "text", text: "Update " },
    { kind: "code", text: "zbus" },
    { kind: "text", text: " to fix " },
    { kind: "code", text: "RUSTSEC-2026-0724" },
    { kind: "text", text: "." },
  ]);
  expect(parseNoteInline("Unclosed `backtick")).toEqual([{ kind: "text", text: "Unclosed `backtick" }]);
});
