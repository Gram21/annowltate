import { useEffect, useRef, useState } from "react";
import { translate } from "../../model/i18n";
import { isMarkup, isShape, NOTE_SIZE, regionOf, toPoints, type Pt, type ShapeKind } from "../../model/markup";
import { annotate, eraseAt, markArea, markText, moveAnnotation, resizeAnnotation, restyleAnnotation, useStore } from "../../state/store";

const NO_DRAGBOX = new Set<ShapeKind>(["ink", "note", "line", "arrow"]);

export function Drag({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const tool = useStore((s) => s.tool);
  const locale = useStore((s) => s.locale);
  const [drag, setDrag] = useState<{ a: Pt; b: Pt } | null>(null);
  const done = useRef(false);
  const trailRef = useRef<Pt[]>([]);
  const [trail, setTrail] = useState<Pt[]>([]);
  const [pending, setPending] = useState<{ kind: ShapeKind; rect: [number, number, number, number] } | null>(null);
  const keyText = useStore((s) => s.keyText);
  const keyNote = keyText?.doc === doc && keyText.page === page ? keyText : null;
  const note = pending ?? keyNote;
  useEffect(() => {
    done.current = false;
  }, [keyText]);
  if (!tool || tool === "sign" || tool === "select" || isMarkup(tool)) return null;
  const at = (e: React.MouseEvent<HTMLDivElement>): Pt => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const box = drag && regionOf(drag.a, drag.b, 1);
  const shape = isShape(tool) ? tool : null;
  const finish = (text: string) => {
    if (done.current) return;
    done.current = true;
    if (note && text.trim()) annotate(doc, page, { kind: note.kind, rect: note.rect, points: [], text });
    setPending(null);
    useStore.setState({ keyText: null });
  };
  const cancelDrag = () => {
    setDrag(null);
    trailRef.current = [];
    setTrail([]);
  };
  return (
    <div
      className="drag"
      onPointerDown={(e) => {
        if (pending) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        const p = at(e);
        setDrag({ a: p, b: p });
        if (shape === "ink" || shape === "line" || shape === "arrow") {
          trailRef.current = [p];
          setTrail([p]);
        }
      }}
      onPointerMove={(e) => {
        if (!drag) return;
        const p = at(e);
        setDrag({ ...drag, b: p });
        if (shape === "ink") {
          trailRef.current.push(p);
          setTrail([...trailRef.current]);
        } else if (shape === "line" || shape === "arrow") {
          trailRef.current = [drag.a, p];
          setTrail([drag.a, p]);
        }
      }}
      onPointerUp={(e) => {
        const end = at(e);
        const r = drag && regionOf(drag.a, end, zoom);
        const pts = trailRef.current;
        trailRef.current = [];
        setDrag(null);
        setTrail([]);
        if (!r) return;
        if (tool === "move" && drag) return moveAnnotation(doc, page, [drag.a.x / zoom, drag.a.y / zoom], [(end.x - drag.a.x) / zoom, (end.y - drag.a.y) / zoom]);
        if (tool === "resize" && drag) return resizeAnnotation(doc, page, [drag.a.x / zoom, drag.a.y / zoom], [(end.x - drag.a.x) / zoom, (end.y - drag.a.y) / zoom]);
        if (tool === "eraser") return eraseAt(doc, page, r[0], r[1]);
        if (tool === "style") return restyleAnnotation(doc, page, [r[0], r[1]]);
        if (tool === "redact.markText") return void markText(doc, page, r);
        if (tool === "redact") {
          if (r[2] > 2 && r[3] > 2) markArea(doc, page, r);
        } else if (shape === "ink") {
          if (pts.length > 1) annotate(doc, page, { kind: "ink", rect: r, points: toPoints(pts, zoom), text: "" });
        } else if (shape === "line" || shape === "arrow") {
          if (drag && (r[2] > 2 || r[3] > 2)) annotate(doc, page, { kind: shape, rect: r, points: toPoints([drag.a, end], zoom), text: "" });
        } else if (shape === "note") (done.current = false, setPending({ kind: "note", rect: [r[0], r[1], NOTE_SIZE, NOTE_SIZE] }));
        else if (shape === "freetext") (done.current = false, setPending({ kind: "freetext", rect: [r[0], r[1], Math.max(r[2], 120), Math.max(r[3], 24)] }));
        else if (shape) {
          if (r[2] > 2 && r[3] > 2) annotate(doc, page, { kind: shape, rect: r, points: [], text: "" });
        }
      }}
      onPointerCancel={cancelDrag}
    >
      {box && (!shape || !NO_DRAGBOX.has(shape)) && <div className="dragbox" style={{ left: box[0], top: box[1], width: box[2], height: box[3] }} />}
      {trail.length > 1 && (
        <svg className="trail">
          <polyline points={trail.map((p) => `${p.x},${p.y}`).join(" ")} />
        </svg>
      )}
      {note && (
        <textarea
          className="notebox"
          aria-label={translate(locale, "note.text")}
          autoFocus
          style={{ left: note.rect[0] * zoom, top: note.rect[1] * zoom, width: Math.max(note.rect[2] * zoom, 140), height: Math.max(note.rect[3] * zoom, 48) }}
          onPointerDown={(e) => e.stopPropagation()}
          onKeyDown={(e) => {
            if (e.key === "Escape") (setPending(null), useStore.setState({ keyText: null }));
            else if (e.key === "Enter" && !e.shiftKey) finish(e.currentTarget.value);
          }}
          onBlur={(e) => finish(e.currentTarget.value)}
        />
      )}
    </div>
  );
}
