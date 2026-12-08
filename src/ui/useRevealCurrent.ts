import { useEffect, type RefObject } from "react";

/** Scrolls the element marked `aria-current` inside `ref` into view when `key` changes. A null key does nothing. */
export function useRevealCurrent(ref: RefObject<HTMLElement | null>, key: string | number | null) {
  useEffect(() => {
    if (key === null) return;
    const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    ref.current?.querySelector<HTMLElement>("[aria-current]")?.scrollIntoView?.({ block: "nearest", behavior: reduced ? "auto" : "smooth" });
  }, [key]);
}
