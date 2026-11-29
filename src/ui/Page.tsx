import { useEffect, useRef, useState } from "react";
import { tileGrid, TILE_SIZE } from "../model/tiles";
import { tileScale } from "../model/zoom";
import { applyMarkup, loadLinks, openLink, loadTile, useStore } from "../state/store";
import type { Link } from "../model/doc";
import { regionOf, type Pt } from "../model/markup";

type Props = { doc: number; rev: number; page: number; width: number; height: number; zoom?: number };

export function Page({ doc, rev, page, width, height, zoom: fixed }: Props) {
  const global = useStore((s) => s.zoom);
  const zoom = fixed ?? global;
  const scale = tileScale(zoom, window.devicePixelRatio);
  const css = zoom / scale;
  return (
    <div id={fixed === undefined ? `page-${page}` : undefined} className="page" style={{ position: "relative", width: width * zoom, height: height * zoom }}>
      {tileGrid(width, height, scale).map(({ x, y }) => (
        <TileCanvas key={`${scale}-${x}-${y}`} {...{ doc, rev, page, scale, x, y, css }} />
      ))}
      {fixed === undefined && <Links {...{ doc, rev, page, zoom }} />}
      {fixed === undefined && <Drag {...{ doc, page, zoom }} />}
      {fixed === undefined && <Marks {...{ doc, page, zoom }} />}
    </div>
  );
}

function TileCanvas({ doc, rev, page, scale, x, y, css }: Omit<Props, "width" | "height" | "zoom"> & { scale: number; x: number; y: number; css: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const io = new IntersectionObserver(([e]) => e?.isIntersecting && setSeen(true), { rootMargin: "200px" });
    io.observe(c);
    return () => io.disconnect();
  }, []);
  useEffect(() => {
    if (!seen) return;
    let live = true;
    loadTile(doc, rev, page, scale, x, y).then((img) => {
      const c = ref.current;
      if (!live || !img || !c) return;
      c.width = img.width;
      c.height = img.height;
      c.style.width = `${img.width * css}px`;
      c.style.height = `${img.height * css}px`;
      c.getContext("2d")!.putImageData(img, 0, 0);
    });
    return () => {
      live = false;
    };
  }, [seen, doc, rev, page, scale, x, y, css]);
  return <canvas ref={ref} style={{ position: "absolute", left: x * TILE_SIZE * css, top: y * TILE_SIZE * css }} />;
}

function Links({ doc, rev, page, zoom }: { doc: number; rev: number; page: number; zoom: number }) {
  const [links, setLinks] = useState<Link[]>([]);
  const jumpTo = useStore((s) => s.jumpTo);
  useEffect(() => {
    let live = true;
    loadLinks(doc, page).then((l) => live && setLinks(l), () => live && setLinks([]));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  return (
    <>
      {links.map((l, i) => (
        <a
          key={i}
          className="link"
          role="link"
          title={l.target.kind === "uri" ? l.target.uri : undefined}
          onClick={() => (l.target.kind === "page" ? jumpTo(l.target.page) : void openLink(l.target.uri))}
          style={{ left: l.x * zoom, top: l.y * zoom, width: l.width * zoom, height: l.height * zoom }}
        />
      ))}
    </>
  );
}

function Marks({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const find = useStore((s) => s.find);
  if (!find || find.doc !== doc) return null;
  return (
    <>
      {find.hits.flatMap((h, hi) =>
        h.page !== page
          ? []
          : h.rects.map(([x, y, w, ht], i) => (
              <span key={`${hi}-${i}`} className={hi === find.index ? "mark cur" : "mark"} style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: ht * zoom }} />
            )),
      )}
    </>
  );
}

function Drag({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const tool = useStore((s) => s.tool);
  const [drag, setDrag] = useState<{ a: Pt; b: Pt } | null>(null);
  if (!tool) return null;
  const at = (e: React.MouseEvent<HTMLDivElement>): Pt => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const box = drag && regionOf(drag.a, drag.b, 1);
  return (
    <div
      className="drag"
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        setDrag({ a: at(e), b: at(e) });
      }}
      onPointerMove={(e) => drag && setDrag({ ...drag, b: at(e) })}
      onPointerUp={(e) => {
        const r = drag && regionOf(drag.a, at(e), zoom);
        if (r && (r[2] > 0 || r[3] > 0)) applyMarkup(doc, page, r);
        setDrag(null);
      }}
      onDoubleClick={(e) => {
        if (tool === "select") applyMarkup(doc, page, regionOf(at(e), at(e), zoom));
      }}
    >
      {box && <div className="dragbox" style={{ left: box[0], top: box[1], width: box[2], height: box[3] }} />}
    </div>
  );
}
