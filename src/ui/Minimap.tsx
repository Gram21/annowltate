import { useLayoutEffect, useRef, type PointerEvent, type RefObject } from "react";
import type { DocInfo } from "../model/doc";
import { translate } from "../model/i18n";
import { MINIMAP_WIDTH, minimapHeight, scrollForPoint, viewportBox } from "../model/minimap";
import { useStore } from "../state/store";
import { Page } from "./Page";

export function Minimap({ doc, view }: { doc: DocInfo; view: RefObject<HTMLElement | null> }) {
  const locale = useStore((s) => s.locale);
  const current = useStore((s) => s.current);
  const box = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);
  const p = doc.pages[current];
  const strip = p ? minimapHeight(p.width, p.height) : 0;

  const geometry = () => {
    const v = view.current;
    const el = document.getElementById(`page-${current}`);
    if (!v || !el) return null;
    const r = el.getBoundingClientRect();
    return { v, page: { top: r.top - v.getBoundingClientRect().top + v.scrollTop, height: r.height } };
  };

  const sync = () => {
    const g = geometry();
    const b = box.current;
    if (!b) return;
    b.hidden = !g;
    if (!g) return;
    const s = viewportBox(g.v, g.page, strip);
    b.style.top = `${s.top}px`;
    b.style.height = `${s.height}px`;
  };

  useLayoutEffect(() => sync());
  useLayoutEffect(() => {
    const v = view.current;
    v?.addEventListener("scroll", sync);
    return () => v?.removeEventListener("scroll", sync);
  });

  if (!p) return null;

  const seek = (e: PointerEvent<HTMLDivElement>) => {
    const g = geometry();
    if (!g) return;
    const y = e.clientY - e.currentTarget.getBoundingClientRect().top;
    g.v.scrollTop = scrollForPoint(y, strip, { clientHeight: g.v.clientHeight, scrollHeight: g.v.scrollHeight }, g.page);
  };

  return (
    <div
      className="minimap"
      role="group"
      aria-label={translate(locale, "minimap.label")}
      style={{ width: MINIMAP_WIDTH }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        dragging.current = true;
        e.currentTarget.setPointerCapture?.(e.pointerId);
        seek(e);
      }}
      onPointerMove={(e) => {
        if (dragging.current) seek(e);
      }}
      onPointerUp={() => {
        dragging.current = false;
      }}
      onPointerCancel={() => {
        dragging.current = false;
      }}
    >
      <div className="minimap-page" style={{ height: strip }}>
        <Page doc={doc.id} rev={doc.rev} page={current} width={p.width} height={p.height} zoom={MINIMAP_WIDTH / p.width} />
        <div ref={box} className="minimap-viewport" aria-hidden="true" />
      </div>
    </div>
  );
}
