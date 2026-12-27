import { useEffect, useRef, type CSSProperties } from "react";
import { cssPx, pageRule, sheetGrid, sheets, type Scale } from "../model/print";
import { tileGrid, TILE_SIZE } from "../model/tiles";
import { loadTile, printNow, useStore } from "../state/store";
import { paintTile } from "./paintTile";
import { PrintDialog } from "./PrintDialog";

const SCALE = 2;

const cell = (width: number, height: number, scale: Scale): CSSProperties =>
  scale === "fit"
    ? { width: "100%", height: "100%", objectFit: "contain" }
    : { width: `${cssPx(width, scale === "actual" ? 100 : scale)}px`, height: `${cssPx(height, scale === "actual" ? 100 : scale)}px`, maxWidth: "none", maxHeight: "none" };

/** REQ-VIW-387 REQ-VIW-388 */
export function Print() {
  const job = useStore((s) => s.printJob);
  const doc = useStore((s) => (job === null ? undefined : s.docs[job.doc]));
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!job || !doc || !root.current) return;
    let live = true;
    const rendered = new Map<number, HTMLCanvasElement>();
    const canvases = [...root.current.querySelectorAll<HTMLCanvasElement>("canvas[data-page]")];
    (async () => {
      for (const c of canvases) {
        const i = Number(c.dataset.page);
        const first = rendered.get(i);
        if (first) {
          c.width = first.width;
          c.height = first.height;
          c.getContext("2d")?.drawImage(first, 0, 0);
          continue;
        }
        const p = doc.pages[i]!;
        c.width = Math.round(p.width * SCALE);
        c.height = Math.round(p.height * SCALE);
        for (const { x, y } of tileGrid(p.width, p.height, SCALE)) {
          const img = await loadTile(doc.id, doc.rev, i, SCALE, x, y, job.opts.annotations);
          if (!live) return;
          if (img) paintTile(c, img, { left: x * TILE_SIZE, top: y * TILE_SIZE });
        }
        rendered.set(i, c);
      }
      await printNow();
      if (live) useStore.setState({ printJob: null });
    })().catch((err: unknown) => {
      if (!live) return;
      console.error("Print failed:", err);
      useStore.setState({ printJob: null });
    });
    return () => {
      live = false;
    };
  }, [job, doc]);
  const { cols, rows } = sheetGrid(job?.opts.perSheet ?? 1, job?.opts.orientation === "landscape");
  return (
    <>
      <PrintDialog />
      {job && doc && (
        <div className={job.opts.grayscale ? "printroot gray" : "printroot"} ref={root}>
          <style>{pageRule(job.opts.orientation, job.opts.margins)}</style>
          {sheets(job.pages, job.opts.perSheet).map((slots, n) => (
            <section key={n} className="print-sheet" style={{ gridTemplateColumns: `repeat(${cols}, 1fr)`, gridTemplateRows: `repeat(${rows}, 1fr)` }}>
              {slots.map((i, k) => (
                <div key={k} className="print-cell">
                  {i !== null && <canvas data-page={i} style={cell(doc.pages[i]!.width, doc.pages[i]!.height, job.opts.scale)} />}
                </div>
              ))}
            </section>
          ))}
        </div>
      )}
    </>
  );
}
