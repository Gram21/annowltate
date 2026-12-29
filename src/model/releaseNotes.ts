export type ReleaseNote = {
  version: string;
  date: string | null;
  body: string;
};

export type NoteBlock =
  | { kind: "heading"; text: string }
  | { kind: "list"; items: string[] }
  | { kind: "paragraph"; text: string };

export type NoteInline = { kind: "text" | "code"; text: string };

type PreId = number | string;
type SemVer = { major: number; minor: number; patch: number; pre: PreId[] };

const CORE_RE = /^(\d+)\.(\d+)\.(\d+)$/;
const PRE_RE = /^[0-9A-Za-z-]+$/;

export function parseSemver(raw: string): SemVer | null {
  let s = raw.trim();
  if (s.startsWith("v") || s.startsWith("V")) s = s.slice(1);
  const plus = s.indexOf("+");
  if (plus >= 0) s = s.slice(0, plus);
  const dash = s.indexOf("-");
  const core = dash >= 0 ? s.slice(0, dash) : s;
  const preStr = dash >= 0 ? s.slice(dash + 1) : null;
  const m = CORE_RE.exec(core);
  if (!m) return null;
  const major = Number(m[1]);
  const minor = Number(m[2]);
  const patch = Number(m[3]);
  if (!Number.isSafeInteger(major) || !Number.isSafeInteger(minor) || !Number.isSafeInteger(patch)) return null;
  const pre: PreId[] = [];
  if (preStr !== null) {
    if (preStr.length === 0) return null;
    for (const part of preStr.split(".")) {
      if (!part || !PRE_RE.test(part)) return null;
      if (/^\d+$/.test(part)) {
        const n = Number(part);
        if (!Number.isSafeInteger(n)) return null;
        pre.push(n);
      } else {
        pre.push(part);
      }
    }
  }
  return { major, minor, patch, pre };
}

export function compareSemver(a: string, b: string): number | null {
  const va = parseSemver(a);
  const vb = parseSemver(b);
  if (!va || !vb) return null;
  if (va.major !== vb.major) return va.major - vb.major;
  if (va.minor !== vb.minor) return va.minor - vb.minor;
  if (va.patch !== vb.patch) return va.patch - vb.patch;
  if (va.pre.length === 0 && vb.pre.length === 0) return 0;
  if (va.pre.length === 0) return 1;
  if (vb.pre.length === 0) return -1;
  const len = Math.min(va.pre.length, vb.pre.length);
  for (let i = 0; i < len; i++) {
    const x = va.pre[i]!;
    const y = vb.pre[i]!;
    if (x === y) continue;
    if (typeof x === "number" && typeof y === "number") return x - y;
    if (typeof x === "number") return -1;
    if (typeof y === "number") return 1;
    return x < y ? -1 : 1;
  }
  return va.pre.length - vb.pre.length;
}

export function isVersionSkipped(available: string, skipped: string | undefined): boolean {
  const target = available.trim();
  const skip = skipped?.trim();
  if (!target || !skip) return false;
  const cmp = compareSemver(target, skip);
  return cmp !== null ? cmp <= 0 : target === skip;
}

export function parseNoteBlocks(body: string): NoteBlock[] {
  const blocks: NoteBlock[] = [];
  const lines = body.replace(/\r\n/g, "\n").split("\n");
  let list: string[] | null = null;
  let para: string[] | null = null;

  const flush = () => {
    if (list) {
      blocks.push({ kind: "list", items: list });
      list = null;
    }
    if (para) {
      blocks.push({ kind: "paragraph", text: para.join(" ") });
      para = null;
    }
  };

  for (const raw of lines) {
    const line = raw.trim();
    if (!line) {
      flush();
      continue;
    }
    const heading = /^#{1,6}\s+(.+)$/.exec(line);
    if (heading) {
      flush();
      blocks.push({ kind: "heading", text: heading[1]!.trim() });
      continue;
    }
    const bullet = /^[-*]\s+(.+)$/.exec(line);
    if (bullet) {
      if (para) flush();
      if (!list) list = [];
      list.push(bullet[1]!.trim());
      continue;
    }
    if (list) flush();
    if (!para) para = [];
    para.push(line);
  }
  flush();
  return blocks;
}

export function parseNoteInline(text: string): NoteInline[] {
  const out: NoteInline[] = [];
  let i = 0;
  while (i < text.length) {
    const open = text.indexOf("`", i);
    if (open < 0) {
      out.push({ kind: "text", text: text.slice(i) });
      break;
    }
    const close = text.indexOf("`", open + 1);
    if (close < 0) {
      out.push({ kind: "text", text: text.slice(i) });
      break;
    }
    if (open > i) out.push({ kind: "text", text: text.slice(i, open) });
    if (close > open + 1) out.push({ kind: "code", text: text.slice(open + 1, close) });
    i = close + 1;
  }
  return out;
}
