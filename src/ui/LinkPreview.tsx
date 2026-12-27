import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import type { PreviewTextItem } from "../model/entryBox";
import { BandCache, cropKey, cropTiles, LINK_PREVIEW, placePreview, previewCrop, type Crop, type Size } from "../model/linkPreview";
import { tileScale } from "../model/zoom";
import { loadTextWords, loadTile, registerDocCloseHook, useStore } from "../state/store";
import { paintTile } from "./paintTile";

/** An internal link target: a 0-based page and the destination's top-left corner in points from the top-left of that page. */
export type PreviewTarget = { page: number; left?: number | null; top?: number | null };
type Rendered = { canvas: HTMLCanvasElement; crop: Crop };

const rendered = new BandCache<Rendered>();
const pageWords = new BandCache<PreviewTextItem[]>();

registerDocCloseHook((doc) => {
  rendered.delete(doc);
  pageWords.delete(doc);
});

const pane = (): Size => ({ width: window.innerWidth, height: window.innerHeight });

/** REQ-VIW-285: the words of the target page, fetched once per page and revision. A failed fetch is not kept, and the preview falls back to a plain window. */
async function wordsOf(doc: number, rev: number, page: number): Promise<PreviewTextItem[]> {
  const key = String(page);
  const hit = pageWords.get(doc, rev, key);
  if (hit) return hit;
  try {
    const words = (await loadTextWords(doc, page)).map(({ text, rect: [x, y, w, h] }) => ({ str: text, x, y, w, h }));
    pageWords.set(doc, rev, key, words);
    return words;
  } catch {
    return [];
  }
}

/**
 * REQ-VIW-285: renders the crop of the target page fitted to the destination's entry, composed from the tiles it crosses
 * at the device pixel ratio, so only that part of the page is rendered and the preview stays sharp. A crop with a
 * missing tile (a stale revision) is neither shown nor kept.
 */
async function renderPreview(doc: number, rev: number, target: PreviewTarget, size: Size, zoom: number): Promise<Rendered | null> {
  const crop = previewCrop(await wordsOf(doc, rev, target.page), size, target.left, target.top, zoom, pane());
  if (!crop) return null;
  const pixelScale = tileScale(crop.scale, window.devicePixelRatio || 1);
  const key = cropKey(target.page, crop, pixelScale);
  const hit = rendered.get(doc, rev, key);
  if (hit) return hit;
  const plan = cropTiles(crop, size, pixelScale);
  const images = await Promise.all(plan.tiles.map((t) => loadTile(doc, rev, target.page, pixelScale, t.x, t.y).catch(() => null)));
  if (images.some((img) => !img)) return null;
  const canvas = document.createElement("canvas");
  canvas.width = plan.width;
  canvas.height = plan.height;
  canvas.style.width = `${crop.width}px`;
  canvas.style.height = `${crop.height}px`;
  plan.tiles.forEach((t, i) => paintTile(canvas, images[i]!, { left: t.left, top: t.top }));
  const out = { canvas, crop };
  rendered.set(doc, rev, key, out);
  return out;
}

function Popup({ doc, rev, target, anchor }: { doc: number; rev: number; target: PreviewTarget; anchor: DOMRect }) {
  const size = useStore((s) => s.docs[doc]?.pages[target.page]);
  const zoom = useStore((s) => s.zoom);
  const [shown, setShown] = useState<Rendered | null>(null);
  const holder = useRef<HTMLDivElement>(null);
  const { page, left, top } = target;
  useEffect(() => {
    if (!size) return;
    let live = true;
    renderPreview(doc, rev, { page, left, top }, size, zoom).then(
      (r) => live && setShown(r),
      () => live && setShown(null),
    );
    return () => {
      live = false;
    };
  }, [doc, rev, page, left, top, size, zoom]);
  useLayoutEffect(() => {
    if (shown) holder.current?.replaceChildren(shown.canvas);
  }, [shown]);
  if (!shown) return null;
  const { crop } = shown;
  const frame = 2 * LINK_PREVIEW.frame;
  const at = placePreview(anchor, { width: crop.width + frame, height: crop.height + frame }, pane());
  return createPortal(
    <div className="link-preview" data-testid="link-preview" aria-hidden="true" style={{ left: at.left, top: at.top }}>
      <div ref={holder} className="link-preview-page" />
    </div>,
    document.body,
  );
}

/**
 * REQ-VIW-285: hover preview of an internal link. Spread `handlers` on the link and render `popup` beside it. The popup
 * opens after the pointer rests on the link for `LINK_PREVIEW.delayMs` and takes no pointer events, so the link stays
 * clickable. Escape closes it until the pointer leaves the link; scrolling, a click or the window losing focus close it.
 */
export function useLinkPreview(doc: number, rev: number, target: PreviewTarget | null) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null);
  const [hovering, setHovering] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const dismissed = useRef(false);
  useEffect(() => () => clearTimeout(timer.current), []);
  useEffect(() => {
    if (!hovering) return;
    const close = () => {
      clearTimeout(timer.current);
      setAnchor(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      dismissed.current = true;
      close();
    };
    const closers = ["wheel", "scroll", "pointerdown"] as const;
    window.addEventListener("keydown", onKey, true);
    for (const type of closers) window.addEventListener(type, close, true);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      for (const type of closers) window.removeEventListener(type, close, true);
      window.removeEventListener("blur", close);
    };
  }, [hovering]);
  if (!target) return { handlers: {}, popup: null };
  const handlers = {
    onPointerEnter: (e: PointerEvent<HTMLElement>) => {
      const el = e.currentTarget;
      dismissed.current = false;
      setHovering(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => {
        if (!dismissed.current) setAnchor(el.getBoundingClientRect());
      }, LINK_PREVIEW.delayMs);
    },
    onPointerLeave: () => {
      clearTimeout(timer.current);
      dismissed.current = false;
      setHovering(false);
      setAnchor(null);
    },
  };
  return { handlers, popup: anchor ? <Popup doc={doc} rev={rev} target={target} anchor={anchor} /> : null };
}
