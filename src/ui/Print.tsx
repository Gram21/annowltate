import { useEffect, useRef } from "react";
import { tileGrid, TILE_SIZE } from "../model/tiles";
import { loadTile, printNow, useStore } from "../state/store";

const SCALE = 2;

export function Print() {
  const printing = useStore((s) => s.printing);
  const annotations = useStore((s) => s.printAnnotations);
  const only = useStore((s) => s.printPages);
  const doc = useStore((s) => (s.active === null ? undefined : s.docs[s.active]));
  const root = useRef<HTMLDivElement>(null);
  const pages = only ?? doc?.pages.map((_, i) => i) ?? [];
  useEffect(() => {
    if (!printing || !doc || !root.current) return;
    let live = true;
    const canvases = [...root.current.querySelectorAll("canvas")];
    (async () => {
      for (const [k, i] of pages.entries()) {
        const p = doc.pages[i]!;
        const c = canvases[k]!;
        c.width = Math.round(p.width * SCALE);
        c.height = Math.round(p.height * SCALE);
        const g = c.getContext("2d")!;
        for (const { x, y } of tileGrid(p.width, p.height, SCALE)) {
          const img = await loadTile(doc.id, doc.rev, i, SCALE, x, y, annotations);
          if (!live) return;
          if (img) g.putImageData(img, x * TILE_SIZE, y * TILE_SIZE);
        }
      }
      await printNow();
      useStore.setState({ printing: false });
    })().catch(() => useStore.setState({ printing: false }));
    return () => {
      live = false;
    };
  }, [printing, doc, annotations, only]);
  if (!printing || !doc) return null;
  return (
    <div className="printroot" ref={root}>
      {pages.map((i) => (
        <canvas key={i} />
      ))}
    </div>
  );
}
