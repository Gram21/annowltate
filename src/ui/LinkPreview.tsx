import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import { translate } from "../model/i18n";
import { BandCache, bandKey, bandTiles, LINK_PREVIEW, placePreview, previewBand, type Band, type Size } from "../model/linkPreview";
import { tileScale } from "../model/zoom";
import { loadTile, useStore } from "../state/store";

/** An internal link target: a 0-based page and the destination's top in points from the top of that page. */
export type PreviewTarget = { page: number; top?: number | null };
type Rendered = { canvas: HTMLCanvasElement; band: Band };

const bands = new BandCache<Rendered>();
const pane = (): Size => ({ width: window.innerWidth, height: window.innerHeight });

/**
 * REQ-VIW-285: composes the band of the target page from the tiles it crosses, so only that part of the page is
 * rendered. A band with a missing tile (a stale revision) is neither shown nor kept.
 */
async function renderBand(doc: number, rev: number, page: number, size: Size, band: Band): Promise<Rendered | null> {
  const pixelScale = tileScale(band.scale, window.devicePixelRatio || 1);
  const key = bandKey(page, band, pixelScale);
  const hit = bands.get(doc, rev, key);
  if (hit) return hit;
  const plan = bandTiles(band, size, pixelScale);
  const images = await Promise.all(plan.tiles.map((t) => loadTile(doc, rev, page, pixelScale, t.x, t.y).catch(() => null)));
  if (images.some((img) => !img)) return null;
  const canvas = document.createElement("canvas");
  canvas.width = plan.width;
  canvas.height = plan.height;
  canvas.style.width = `${band.width}px`;
  canvas.style.height = `${band.height}px`;
  const ctx = canvas.getContext("2d");
  plan.tiles.forEach((t, i) => ctx?.putImageData(images[i]!, t.left, t.top));
  const out = { canvas, band };
  bands.set(doc, rev, key, out);
  return out;
}

function Popup({ doc, rev, target, anchor }: { doc: number; rev: number; target: PreviewTarget; anchor: DOMRect }) {
  const size = useStore((s) => s.docs[doc]?.pages[target.page]);
  const label = useStore((s) => s.docs[doc]?.labels?.[target.page]) || String(target.page + 1);
  const locale = useStore((s) => s.locale);
  const [shown, setShown] = useState<Rendered | null>(null);
  const holder = useRef<HTMLDivElement>(null);
  const { page, top } = target;
  useEffect(() => {
    if (!size) return;
    let live = true;
    renderBand(doc, rev, page, size, previewBand(size, top, pane())).then(
      (r) => live && setShown(r),
      () => live && setShown(null),
    );
    return () => {
      live = false;
    };
  }, [doc, rev, page, top, size]);
  useLayoutEffect(() => {
    if (shown) holder.current?.replaceChildren(shown.canvas);
  }, [shown]);
  if (!shown) return null;
  const { band } = shown;
  const at = placePreview(anchor, band, pane());
  return createPortal(
    <div className="link-preview" data-testid="link-preview" aria-hidden="true" style={{ left: at.left, top: at.top, width: band.width, height: band.height }}>
      <div ref={holder} className="link-preview-page" />
      {band.marker !== null && band.marker <= band.height && <div className="link-preview-marker" style={{ top: Math.round(band.marker) }} />}
      <div className="link-preview-label">{translate(locale, "link.previewPage").replace("{}", label)}</div>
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
