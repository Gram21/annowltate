import { useEffect, useRef, useState } from "react";
import { TILE_SIZE } from "../../model/tiles";
import { loadPageText, loadTile } from "../../state/store";
import { paintTile } from "../paintTile";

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
    let live = true;
    loadTile(doc, rev, page, TILE_SIZE / Math.max(width, height), 0, 0, true, () => live).then((img) => {
      const c = ref.current;
      if (!live || !img || !c) return;
      paintTile(c, img);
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
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const io = new IntersectionObserver(([e]) => e?.isIntersecting && setSeen(true), { root: c.closest(".view, .sidebar"), rootMargin: "200px" });
    io.observe(c);
    return () => io.disconnect();
  }, []);
  useEffect(() => {
    if (!seen) return;
    let live = true;
    loadTile(doc, rev, page, scale, x, y, true, () => live).then((img) => {
      const c = ref.current;
      if (!live || !img || !c) return;
      paintTile(c, img, { css });
    });
    return () => {
      live = false;
    };
  }, [seen, doc, rev, page, scale, x, y, css]);
  return <canvas ref={ref} style={{ position: "absolute", left: x * TILE_SIZE * css, top: y * TILE_SIZE * css, width: w * css, height: h * css }} />;
}
