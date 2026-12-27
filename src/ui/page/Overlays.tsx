import { useEffect, useRef } from "react";
import { useStore } from "../../state/store";

export function KeyCursor({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const keys = useStore((s) => s.keys);
  const announce = useStore((s) => s.announce);
  const live = useStore((s) => s.current === page && s.active === doc);
  const at = keys?.doc === doc && keys.page === page ? keys : null;
  return (
    <>
      {at && <span className="mark cur" style={{ left: at.x * zoom - 4, top: at.y * zoom - 4, width: 8, height: 8 }} />}
      {live && <span role="status" aria-live="polite" className="sr-only">{announce}</span>}
    </>
  );
}

export function SyncMark({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const sync = useStore((s) => s.synctex);
  if (!sync || sync.doc !== doc || sync.page !== page) return null;
  const [x, y, w, ht] = sync.rect;
  return <span className="mark cur" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: Math.max(ht, 2) * zoom }} />;
}

export function AnnotMark({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const sel = useStore((s) => s.annotSel);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    ref.current?.scrollIntoView({ block: "center" });
  }, [sel]);
  if (!sel || sel.doc !== doc || sel.page !== page) return null;
  const [x, y, w, ht] = sel.rect;
  return <span ref={ref} className="mark cur" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: Math.max(ht, 2) * zoom }} />;
}

export function Marks({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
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

export function RedactMarks({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const marks = useStore((s) => s.redactMarks[doc]);
  return (
    <>
      {marks?.map(({ page: p, rect: [x, y, w, ht] }, i) =>
        p !== page ? null : <span key={i} className="redactmark" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: ht * zoom }} />,
      )}
    </>
  );
}
