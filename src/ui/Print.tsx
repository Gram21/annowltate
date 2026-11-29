import { useEffect, useRef } from "react";
import { tileGrid, TILE_SIZE } from "../model/tiles";
import { loadTile, printNow, useStore } from "../state/store";

const SCALE = 2;

export function Print() {
  const printing = useStore((s) => s.printing);
  const annotations = useStore((s) => s.printAnnotations);
  const doc = useStore((s) => (s.active === null ? undefined : s.docs[s.active]));
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!printing || !doc || !root.current) return;
    let live = true;
    const canvases = [...root.current.querySelectorAll("canvas")];
    (async () => {
      for (const [i, p] of doc.pages.entries()) {
        const c = canvases[i]!;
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
  }, [printing, doc, annotations]);
  if (!printing || !doc) return null;
  return (
    <div className="printroot" ref={root}>
      {doc.pages.map((_, i) => (
        <canvas key={i} />
      ))}
    </div>
  );
}
