import { useEffect, useRef, useState } from "react";
import { translate } from "../../model/i18n";
import type { Pt } from "../../model/markup";
import { resizeKeepingAspect, signatureRect } from "../../model/signature";
import { placeSignature, useStore } from "../../state/store";
import { Tip } from "../Tooltip";

export function SignGhost({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const tool = useStore((s) => s.tool);
  const png = useStore((s) => (s.signature === null ? undefined : s.signatures[s.signature]));
  const index = useStore((s) => s.signature);
  const locale = useStore((s) => s.locale);
  const width = useStore((s) => s.signWidth);
  const [pos, setPos] = useState<Pt | null>(null);
  const [aspect, setAspect] = useState(2);
  const [placed, setPlaced] = useState<{ x: number; y: number; w: number } | null>(null);
  const placedRef = useRef<HTMLDivElement>(null);
  const grab = useRef<{ x: number; y: number; w: number; px: number; py: number; move: boolean } | null>(null);
  const isPlaced = placed !== null;

  useEffect(() => {
    if (tool !== "sign") setPlaced(null);
  }, [tool]);

  useEffect(() => {
    if (isPlaced) placedRef.current?.focus();
  }, [isPlaced]);

  if (tool !== "sign" || png === undefined || index === null) return null;
  const src = `data:image/png;base64,${png}`;
  const at = (e: React.MouseEvent<HTMLDivElement>): Pt => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const commit = () => placed && placeSignature(doc, page, [placed.x, placed.y, placed.w, placed.w / aspect], index);
  if (placed) {
    return (
      <div
        ref={placedRef}
        className="drag signghost placed"
        tabIndex={0}
        onKeyDown={(e) => (e.key === "Enter" ? commit() : e.key === "Escape" && setPlaced(null))}
        onContextMenu={(e) => (e.preventDefault(), setPlaced(null))}
        onPointerMove={(e) => {
          const g = grab.current;
          if (!g) return;
          const dx = (e.clientX - g.px) / zoom;
          const dy = (e.clientY - g.py) / zoom;
          setPlaced(g.move ? { x: Math.max(0, g.x + dx), y: Math.max(0, g.y + dy), w: g.w } : { x: g.x, y: g.y, w: resizeKeepingAspect(g.w, dx) });
        }}
        onPointerUp={() => (grab.current = null)}
        onPointerCancel={() => (grab.current = null)}
      >
        <div
          className="sigbox"
          style={{ left: placed.x * zoom, top: placed.y * zoom, width: placed.w * zoom, height: (placed.w / aspect) * zoom }}
          onPointerDown={(e) => {
            e.currentTarget.parentElement?.setPointerCapture(e.pointerId);
            grab.current = { ...placed, px: e.clientX, py: e.clientY, move: true };
          }}
        >
          <img alt="" src={src} />
          <span
            className="grip"
            onPointerDown={(e) => {
              e.stopPropagation();
              e.currentTarget.parentElement?.parentElement?.setPointerCapture(e.pointerId);
              grab.current = { ...placed, px: e.clientX, py: e.clientY, move: false };
            }}
          />
          <Tip label={translate(locale, "sign.place")}>
            <button className="apply" aria-label={translate(locale, "sign.place")} onPointerDown={(e) => e.stopPropagation()} onClick={commit}>✓</button>
          </Tip>
        </div>
      </div>
    );
  }
  return (
    <div
      className="drag signghost"
      onPointerMove={(e) => setPos(at(e))}
      onPointerLeave={() => setPos(null)}
      onClick={(e) => {
        const p = at(e);
        const [x, y, w] = signatureRect(p.x / zoom, p.y / zoom, width, aspect);
        setPlaced({ x, y, w });
      }}
      onContextMenu={(e) => (e.preventDefault(), useStore.setState({ tool: null }))}
    >
      {pos && (
        <img
          alt=""
          src={src}
          onLoad={(e) => setAspect(e.currentTarget.naturalWidth / e.currentTarget.naturalHeight)}
          style={{ left: pos.x - (width * zoom) / 2, top: pos.y - (width * zoom) / aspect / 2, width: width * zoom }}
        />
      )}
    </div>
  );
}
