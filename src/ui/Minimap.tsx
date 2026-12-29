import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";
import type { DocInfo } from "../model/doc";
import { translate } from "../model/i18n";
import {
  MINIMAP_INSET,
  MINIMAP_MARKER,
  MINIMAP_WIDTH,
  minimapHeight,
  minimapPageX,
  minimapScale,
  pageTops,
  pagesIn,
  scrollLeftAfter,
  scrollTopAfter,
  stripOffset,
  viewportBox,
  visibleSpan,
  type Viewport,
} from "../model/minimap";
import { useStore } from "../state/store";
import { Page } from "./Page";

function measurePageLeft(v: HTMLElement): number {
  const page = v.querySelector<HTMLElement>("#page-0");
  return page ? page.getBoundingClientRect().left - v.getBoundingClientRect().left - v.clientLeft + v.scrollLeft : 0;
}

function frameOf(v: HTMLElement, pageWidth: number, pageLeft: number): Viewport {
  return { scrollTop: v.scrollTop, clientHeight: v.clientHeight, scrollLeft: v.scrollLeft, clientWidth: v.clientWidth, pageLeft, pageWidth };
}

export function Minimap({ doc, view }: { doc: DocInfo; view: RefObject<HTMLElement | null> }) {
  const locale = useStore((s) => s.locale);
  const zoom = useStore((s) => s.zoom);
  const [viewH, setViewH] = useState(0);
  const [range, setRange] = useState<[number, number]>([0, -1]);
  const self = useRef<HTMLDivElement>(null);
  const strip = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const last = useRef<{ x: number; y: number } | null>(null);
  const ref = doc.pages[0];
  const heights = useMemo(() => doc.pages.map((p) => p.height * zoom), [doc.pages, zoom]);
  const tops = useMemo(() => pageTops(heights), [heights]);
  const height = minimapHeight(viewH);
  const scale = ref ? minimapScale(ref.width * zoom) : 1;
  const markerY = MINIMAP_MARKER * height;
  const pageWidth = ref ? ref.width * zoom : 0;
  const geo = useRef({ scale, markerY, height, tops, heights, pageWidth, pageLeft: 0, scrollbarWidth: 0 });

  const sync = useCallback(() => {
    const v = view.current;
    const s = strip.current;
    const b = box.current;
    const me = self.current;
    if (!v || !s || !b || !me) return;
    const g = geo.current;
    const f = frameOf(v, g.pageWidth, g.pageLeft);
    s.style.transform = `translateY(${stripOffset(f, g.scale, g.markerY)}px)`;
    const vb = viewportBox(f, g.scale, g.markerY);
    b.style.top = `${vb.top}px`;
    b.style.height = `${vb.height}px`;
    b.style.left = `${vb.left}px`;
    b.style.width = `${vb.width}px`;
    me.style.right = `${MINIMAP_INSET + g.scrollbarWidth}px`;
    const next = pagesIn(g.tops, g.heights, visibleSpan(f, g.scale, g.markerY, g.height));
    setRange((prev) => (prev[0] === next[0] && prev[1] === next[1] ? prev : next));
  }, [view]);

  useLayoutEffect(() => {
    const v = view.current;
    geo.current = {
      scale,
      markerY,
      height,
      tops,
      heights,
      pageWidth,
      pageLeft: v ? measurePageLeft(v) : 0,
      scrollbarWidth: v ? v.offsetWidth - v.clientWidth : 0,
    };
    sync();
  }, [scale, markerY, height, tops, heights, pageWidth, view, sync]);

  useEffect(() => {
    const v = view.current;
    if (!v) return;
    let frame = 0;
    const schedule = () => {
      if (!frame) {
        frame = requestAnimationFrame(() => {
          frame = 0;
          sync();
        });
      }
    };
    const measure = () => {
      geo.current.pageLeft = measurePageLeft(v);
      geo.current.scrollbarWidth = v.offsetWidth - v.clientWidth;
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
  }, [view, sync]);

  if (!ref || !height) return null;

  const seek = (dx: number, dy: number) => {
    const v = view.current;
    if (!v) return;
    v.scrollTop = scrollTopAfter(v, dy / geo.current.scale);
    v.scrollLeft = scrollLeftAfter(v, dx / geo.current.scale);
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
        last.current = { x: e.clientX, y: e.clientY };
        const r = e.currentTarget.getBoundingClientRect();
        const v = view.current;
        const vb = v ? viewportBox(frameOf(v, geo.current.pageWidth, geo.current.pageLeft), geo.current.scale, markerY) : undefined;
        seek(vb ? e.clientX - r.left - (vb.left + vb.width / 2) : 0, e.clientY - r.top - markerY);
      }}
      onPointerMove={(e) => {
        if (last.current === null) return;
        seek(last.current.x - e.clientX, last.current.y - e.clientY);
        last.current = { x: e.clientX, y: e.clientY };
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
            <div key={i} className="minimap-page" style={{ top: tops[i]! * scale, left: minimapPageX(p.width, miniZoom), width: p.width * miniZoom, height: p.height * miniZoom }}>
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
