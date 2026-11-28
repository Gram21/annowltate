import { useEffect, useRef, useState } from "react";
import { tileGrid, TILE_SIZE } from "../model/tiles";
import { tileScale } from "../model/zoom";
import { loadTile, useStore } from "../state/store";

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
