import { useEffect, useState, type RefObject } from "react";

/** Indices of the pages inside `root` that are within two screens of its viewport, or null when the browser cannot observe. */
export function useNearPages(root: RefObject<HTMLElement | null>, key: string): ReadonlySet<number> | null {
  const observable = typeof IntersectionObserver !== "undefined";
  const [near, setNear] = useState<ReadonlySet<number>>(new Set());
  useEffect(() => {
    const el = root.current;
    if (!el || !observable) return;
    setNear(new Set());
    const io = new IntersectionObserver(
      (entries) =>
        setNear((prev) => {
          const next = new Set(prev);
          for (const e of entries) next[e.isIntersecting ? "add" : "delete"](Number((e.target as HTMLElement).dataset.page));
          return next;
        }),
      { root: el, rootMargin: "200% 0px" },
    );
    el.querySelectorAll(".page[data-page]").forEach((page) => io.observe(page));
    return () => io.disconnect();
  }, [root, observable, key]);
  return observable ? near : null;
}
