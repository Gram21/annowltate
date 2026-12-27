import { useEffect, useState } from "react";
import { translate } from "../../model/i18n";
import { editNote, loadNotes, moveAnnotation, resizeAnnotation, useStore } from "../../state/store";

/** REQ-ANN-85, REQ-ANN-90, REQ-ANN-95: with the select tool, click a sticky note to edit its text, drag it to move it, drag its corner to resize it. */
export function Notes({ doc, rev, page, zoom, width, height }: { doc: number; rev: number; page: number; zoom: number; width: number; height: number }) {
  const tool = useStore((s) => s.tool);
  const locale = useStore((s) => s.locale);
  const [notes, setNotes] = useState<Awaited<ReturnType<typeof loadNotes>>>([]);
  const [grab, setGrab] = useState<{ i: number; px: number; py: number; dx: number; dy: number; size: boolean } | null>(null);
  useEffect(() => {
    let live = true;
    loadNotes(doc, page).then((l) => live && setNotes(l), () => live && setNotes([]));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  if (tool && tool !== "select") return null;
  return (
    <>
      {notes.map((n, i) => {
        const [x, y, w, h] = n.rect;
        const g = grab?.i === i ? grab : null;
        const [dx, dy] = g ? [g.dx, g.dy] : [0, 0];
        const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi);
        const start = (size: boolean) => (e: React.PointerEvent<HTMLElement>) => {
          e.stopPropagation();
          e.currentTarget.setPointerCapture(e.pointerId);
          setGrab({ i, px: e.clientX, py: e.clientY, dx: 0, dy: 0, size });
        };
        return (
          <div
            key={n.index}
            role="button"
            tabIndex={0}
            className="notehit"
            aria-label={`${translate(locale, "note.text")}: ${n.contents}`}
            style={{ left: x * zoom + (g?.size ? 0 : dx), top: y * zoom + (g?.size ? 0 : dy), width: w * zoom + (g?.size ? dx : 0), height: h * zoom + (g?.size ? dy : 0) }}
            onPointerDown={start(false)}
            onPointerMove={(e) => {
              if (!g) return;
              const mx = e.clientX - g.px;
              const my = e.clientY - g.py;
              setGrab(g.size ? { ...g, dx: Math.max(mx, 8 - w * zoom), dy: Math.max(my, 8 - h * zoom) } : { ...g, dx: clamp(mx, -x * zoom, (width - x - w) * zoom), dy: clamp(my, -y * zoom, (height - y - h) * zoom) });
            }}
            onPointerUp={() => {
              setGrab(null);
              if (!g) return;
              const by = [g.dx / zoom, g.dy / zoom];
              if (g.size) resizeAnnotation(doc, page, n.at, by);
              else if (Math.hypot(g.dx, g.dy) < 3) editNote(doc, n);
              else moveAnnotation(doc, page, n.at, by);
            }}
            onPointerCancel={() => setGrab(null)}
            onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), editNote(doc, n))}
          >
            <span className="notegrip" onPointerDown={start(true)} />
          </div>
        );
      })}
    </>
  );
}
