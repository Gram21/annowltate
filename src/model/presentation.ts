import { clampPage } from "./views";

export type Blank = "black" | "white" | null;

export const IDLE_MS = 3000;
export const WHEEL_GAP_MS = 400;

const NEXT_KEYS = ["ArrowRight", "ArrowDown", "PageDown", " "];
const PREV_KEYS = ["ArrowLeft", "ArrowUp", "PageUp"];
const MAX_DIGITS = 6;

export type Shown = { count: number; current: number; buffer: string; blank: Blank };

// REQ-VIW-214 REQ-VIW-215 REQ-VIW-216 REQ-VIW-218
export type Step = { handled: boolean; exit?: boolean; page?: number; buffer: string; blank: Blank };

export function presentKey(key: string, shift: boolean, s: Shown): Step {
  if (s.blank) return { handled: true, buffer: "", blank: null };
  if (key === "Escape") return { handled: true, exit: true, buffer: "", blank: null };
  if (/^[0-9]$/.test(key)) return { handled: true, buffer: (s.buffer + key).slice(-MAX_DIGITS), blank: null };
  if (key === "Enter") {
    if (!s.buffer) return { handled: false, buffer: s.buffer, blank: null };
    return { handled: true, page: clampPage(Number(s.buffer) - 1, s.count), buffer: "", blank: null };
  }
  const go = (page: number): Step => ({ handled: true, page: clampPage(page, s.count), buffer: "", blank: null });
  if (key === "Home") return go(0);
  if (key === "End") return go(s.count - 1);
  if (NEXT_KEYS.includes(key) && !(key === " " && shift)) return go(s.current + 1);
  if (PREV_KEYS.includes(key) || key === " ") return go(s.current - 1);
  const letter = key.toLowerCase();
  if (letter === "b" || letter === "w") return { handled: true, buffer: "", blank: letter === "b" ? "black" : "white" };
  return { handled: false, buffer: s.buffer, blank: null };
}

// REQ-VIW-217
export function idleState(lastMove: number, now: number): { hidden: boolean; recheckIn: number } {
  const elapsed = Math.max(0, now - lastMove);
  return { hidden: elapsed >= IDLE_MS, recheckIn: Math.max(0, IDLE_MS - elapsed) };
}

// REQ-VIW-215
export function wheelDirection(deltaY: number, now: number, last: number): 1 | -1 | 0 {
  if (deltaY === 0 || now - last < WHEEL_GAP_MS) return 0;
  return deltaY > 0 ? 1 : -1;
}
