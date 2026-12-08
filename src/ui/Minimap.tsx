import { useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent, type RefObject } from "react";
import type { DocInfo } from "../model/doc";
import { translate } from "../model/i18n";
import { MINIMAP_INSET, MINIMAP_MARKER, MINIMAP_WIDTH, minimapHeight, minimapScale, pageTops, pagesIn, scrollTopAfter, stripOffset, viewportBox, visibleSpan } from "../model/minimap";
import { useStore } from "../state/store";
import { Page } from "./Page";

export function Minimap({ doc, view }: { doc: DocInfo; view: RefObject<HTMLElement | null> }) {
  const locale = useStore((s) => s.locale);
  const zoom = useStore((s) => s.zoom);
  const [viewH, setViewH] = useState(0);
  const [range, setRange] = useState<[number, number]>([0, -1]);
  const self = useRef<HTMLDivElement>(null);
  const strip = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const last = useRef<number | null>(null);
  const ref = doc.pages[0];
  const heights = useMemo(() => doc.pages.map((p) => p.height * zoom), [doc.pages, zoom]);
  const tops = useMemo(() => pageTops(heights), [heights]);
  const height = ref ? minimapHeight(viewH, ref.height / ref.width) : 0;
  const scale = ref ? minimapScale(ref.width * zoom) : 1;
  const markerY = MINIMAP_MARKER * height;
  const geo = useRef({ scale, markerY, height, tops, heights });
  geo.current = { scale, markerY, height, tops, heights };

  const sync = () => {
    const v = view.current;
    const s = strip.current;
    const b = box.current;
    const me = self.current;
    if (!v || !s || !b || !me) return;
    const g = geo.current;
    s.style.transform = `translateY(${stripOffset(v, g.scale, g.markerY)}px)`;
    const vb = viewportBox(v, g.scale, g.markerY);
    b.style.top = `${vb.top}px`;
    b.style.height = `${vb.height}px`;
    me.style.right = `${MINIMAP_INSET + v.offsetWidth - v.clientWidth}px`;
    const next = pagesIn(g.tops, g.heights, visibleSpan(v, g.scale, g.markerY, g.height));
    setRange((prev) => (prev[0] === next[0] && prev[1] === next[1] ? prev : next));
  };

  useLayoutEffect(() => sync());

  useEffect(() => {
    const v = view.current;
    if (!v) return;
    let frame = 0;
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(() => {
        frame = 0;
        sync();
      });
    };
    const measure = () => {
      setViewH(v.clientHeight);
      schedule();
    };
    const observer = new ResizeObserver(measure);
    observer.observe(v);
    v.addEventListener("scroll", schedule, { passive: true });
    measure();
    return () => {
      observer.disconnect();
      v.removeEventListener("scroll", schedule);
      cancelAnimationFrame(frame);
    };
  }, []);

  if (!ref) return null;

  const seek = (dy: number) => {
    const v = view.current;
    if (v) v.scrollTop = scrollTopAfter(v, dy / geo.current.scale);
  };

  const miniZoom = MINIMAP_WIDTH / ref.width;
  const pages = doc.pages.slice(Math.max(0, range[0]), range[1] + 1);

  return (
    <div
      ref={self}
      className="minimap"
      role="group"
      aria-label={translate(locale, "minimap.label")}
      style={{ width: MINIMAP_WIDTH, height }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture?.(e.pointerId);
        last.current = e.clientY;
        seek(e.clientY - e.currentTarget.getBoundingClientRect().top - markerY);
      }}
      onPointerMove={(e) => {
        if (last.current === null) return;
        seek(last.current - e.clientY);
        last.current = e.clientY;
      }}
      onPointerUp={() => {
        last.current = null;
      }}
      onPointerCancel={() => {
        last.current = null;
      }}
      onWheel={(e) => {
        const v = view.current;
        if (v) v.scrollTop += e.deltaY;
      }}
    >
      <div ref={strip} className="minimap-strip">
        {pages.map((p, k) => {
          const i = range[0] + k;
          return (
            <div key={i} className="minimap-page" style={{ top: tops[i]! * scale, left: (MINIMAP_WIDTH - p.width * miniZoom) / 2, width: p.width * miniZoom, height: p.height * miniZoom }}>
              <Page doc={doc.id} rev={doc.rev} page={i} width={p.width} height={p.height} zoom={miniZoom} />
            </div>
          );
        })}
      </div>
      <div ref={box} className="minimap-viewport" aria-hidden="true" />
      <div className="minimap-marker" aria-hidden="true" style={{ top: markerY }} />
    </div>
  );
}
