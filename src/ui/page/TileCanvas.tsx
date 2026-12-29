import { useEffect, useRef, useState } from "react";
import { TILE_SIZE } from "../../model/tiles";
import { getCachedPage, getCachedTile, loadPage, loadPageText, loadTile, TILE_PRIORITY } from "../../state/store";
import { paintTile } from "../paintTile";

type TileVisibility = "hidden" | "preload" | "visible";
type TileListener = (vis: TileVisibility) => void;
type SharedObserver = {
  ctor: typeof IntersectionObserver;
  io: IntersectionObserver;
  listeners: Map<Element, TileListener>;
  root: Element | null;
};

const rootObservers = new WeakMap<Element, SharedObserver>();
let viewportObserver: SharedObserver | null = null;

function isOnScreen(rect: DOMRectReadOnly, root: Element | null): boolean {
  const vr = root ? root.getBoundingClientRect() : { top: 0, bottom: window.innerHeight, left: 0, right: window.innerWidth };
  if (vr.bottom === vr.top && vr.right === vr.left) return true;
  return rect.bottom >= vr.top && rect.top <= vr.bottom && rect.right >= vr.left && rect.left <= vr.right;
}

function getSharedObserver(root: Element | null): SharedObserver {
  const ctor = globalThis.IntersectionObserver;
  const existing = root ? rootObservers.get(root) : viewportObserver;
  if (existing && existing.ctor === ctor) return existing;
  if (existing) existing.io.disconnect();
  const listeners = new Map<Element, TileListener>();
  const margin = root?.classList.contains("view") ? "100% 200px" : "200px";
  const io = new ctor(
    (entries) => {
      const vr = root ? root.getBoundingClientRect() : { top: 0, bottom: window.innerHeight, left: 0, right: window.innerWidth };
      const unmeasured = vr.bottom === vr.top && vr.right === vr.left;
      for (const e of entries) {
        const cb = listeners.get(e.target);
        if (!cb) continue;
        if (!e.isIntersecting) {
          cb("hidden");
          continue;
        }
        const r = e.boundingClientRect;
        const visible = unmeasured || (r.bottom >= vr.top && r.top <= vr.bottom && r.right >= vr.left && r.left <= vr.right);
        cb(visible ? "visible" : "preload");
      }
    },
    { root, rootMargin: margin },
  );
  const shared: SharedObserver = { ctor, io, listeners, root };
  if (root) rootObservers.set(root, shared);
  else viewportObserver = shared;
  return shared;
}

function observeTile(el: Element, root: Element | null, cb: TileListener): () => void {
  const shared = getSharedObserver(root);
  shared.listeners.set(el, cb);
  shared.io.observe(el);
  return () => {
    shared.listeners.delete(el);
    shared.io.unobserve?.(el);
    if (shared.listeners.size === 0) {
      shared.io.disconnect();
      if (root) {
        if (rootObservers.get(root) === shared) rootObservers.delete(root);
      } else if (viewportObserver === shared) {
        viewportObserver = null;
      }
    }
  };
}

/** REQ-NFR-310 */
export function PageText({ doc, rev, page }: { doc: number; rev: number; page: number }) {
  const [text, setText] = useState("");
  useEffect(() => {
    let live = true;
    void loadPageText(doc, page, () => live).then((t) => live && setText(t));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  return text ? <div className="sr-only">{text}</div> : null;
}

export function Backdrop({ doc, rev, page, width, height }: { doc: number; rev: number; page: number; width: number; height: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    const scale = TILE_SIZE / Math.max(width, height);
    const cached = getCachedTile?.(doc, rev, page, scale, 0, 0, true);
    if (cached && c) {
      paintTile(c, cached);
      return;
    }
    let live = true;
    const root = c?.closest(".view") ?? null;
    loadTile(
      doc,
      rev,
      page,
      scale,
      0,
      0,
      true,
      () => live,
      () => {
        const el = ref.current;
        if (!el) return TILE_PRIORITY.preload;
        return isOnScreen(el.getBoundingClientRect(), root) ? TILE_PRIORITY.backdrop : TILE_PRIORITY.preload;
      },
    ).then((img) => {
      const target = ref.current;
      if (!live || !img || !target) return;
      paintTile(target, img);
    });
    return () => {
      live = false;
    };
  }, [doc, rev, page, width, height]);
  return <canvas ref={ref} className="backdrop" style={{ position: "absolute", left: 0, top: 0, width: "100%", height: "100%" }} />;
}

export function TileCanvas({
  doc,
  rev,
  page,
  scale,
  x,
  y,
  w,
  h,
  css,
  wholePage = false,
}: {
  doc: number;
  rev: number;
  page: number;
  scale: number;
  x: number;
  y: number;
  w: number;
  h: number;
  css: number;
  wholePage?: boolean;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const sx = x * TILE_SIZE;
    const sy = y * TILE_SIZE;
    const paint = (target: HTMLCanvasElement, img: ImageData, isFullPage: boolean) => {
      if (isFullPage) paintTile(target, img, { sx, sy, sw: w, sh: h, css });
      else paintTile(target, img, { css });
    };
    const cachedPage = wholePage ? getCachedPage?.(doc, rev, page, scale, true) : null;
    if (cachedPage) {
      paint(c, cachedPage, true);
      return;
    }
    const cached = getCachedTile?.(doc, rev, page, scale, x, y, true);
    if (cached) {
      paint(c, cached, false);
      return;
    }
    const root = c.closest(".view, .sidebar, .minimap");
    const isThumb = Boolean(root?.classList.contains("sidebar") || root?.classList.contains("minimap"));
    let mounted = true;
    let painted = false;
    let vis: TileVisibility = "hidden";
    let cancelPending: (() => void) | null = null;

    const start = () => {
      if (!mounted || painted || cancelPending) return;
      let live = true;
      cancelPending = () => {
        live = false;
      };
      const priority = () => (isThumb ? TILE_PRIORITY.thumbnail : vis === "visible" ? TILE_PRIORITY.visible : TILE_PRIORITY.preload);
      const req = wholePage
        ? loadPage(doc, rev, page, scale, true, () => mounted && live, priority)
        : loadTile(doc, rev, page, scale, x, y, true, () => mounted && live, priority);
      void req.then((img) => {
        cancelPending = null;
        const target = ref.current;
        if (!mounted || !live || !img || !target) return;
        paint(target, img, wholePage);
        painted = true;
      });
    };

    const stopObserve = observeTile(c, root, (next) => {
      vis = next;
      if (next === "hidden") {
        if (!painted && cancelPending) {
          cancelPending();
          cancelPending = null;
        }
      } else {
        start();
      }
    });

    return () => {
      mounted = false;
      cancelPending?.();
      cancelPending = null;
      stopObserve();
    };
  }, [doc, rev, page, scale, x, y, w, h, css, wholePage]);
  return <canvas ref={ref} style={{ position: "absolute", left: x * TILE_SIZE * css, top: y * TILE_SIZE * css, width: w * css, height: h * css }} />;
}
