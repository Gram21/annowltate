import { useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { translate, type Key } from "../model/i18n";
import { cropBounds, hexRgb, recolor, removeBackground } from "../model/signature";
import { addSignature, pickSignature, removeSignature, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { Tip } from "./Tooltip";
import { useDialog } from "./useDialog";

const MAX_SIDE = 800;
const PAD_W = 800;
const PAD_H = 240;
const prefix = "data:image/png;base64,";
type Mode = "image" | "draw" | "type";
const FONTS = ["'Snell Roundhand', 'Brush Script MT', 'Segoe Script', cursive", "'Bradley Hand', 'Comic Sans MS', cursive"];

function toImage(c: HTMLCanvasElement, done: (i: HTMLImageElement) => void) {
  const i = new Image();
  i.onload = () => done(i);
  i.src = c.toDataURL("image/png");
}

function typedCanvas(text: string, font: string): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = PAD_W;
  c.height = PAD_H;
  const g = c.getContext("2d");
  if (!g) return c;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, c.width, c.height);
  g.fillStyle = "#000";
  g.textBaseline = "middle";
  g.font = `120px ${font}`;
  g.fillText(text, 20, c.height / 2, c.width - 40);
  return c;
}

function DrawPad({ onChange, clearLabel }: { onChange: (i: HTMLImageElement) => void; clearLabel: string }) {
  const pad = useRef<HTMLCanvasElement>(null);
  const last = useRef<[number, number] | null>(null);
  const blank = () => {
    const g = pad.current?.getContext("2d");
    if (!g) return;
    g.fillStyle = "#fff";
    g.fillRect(0, 0, PAD_W, PAD_H);
  };
  useEffect(blank, []);
  const at = (e: React.PointerEvent): [number, number] => {
    const r = pad.current!.getBoundingClientRect();
    return [((e.clientX - r.left) * PAD_W) / r.width, ((e.clientY - r.top) * PAD_H) / r.height];
  };
  const line = (a: [number, number], b: [number, number]) => {
    const g = pad.current?.getContext("2d");
    if (!g) return;
    g.strokeStyle = "#000";
    g.lineWidth = 6;
    g.lineCap = "round";
    g.beginPath();
    g.moveTo(a[0], a[1]);
    g.lineTo(b[0], b[1]);
    g.stroke();
  };
  return (
    <div>
      <canvas
        ref={pad}
        width={PAD_W}
        height={PAD_H}
        className="sigpad"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          last.current = at(e);
          line(last.current, last.current);
        }}
        onPointerMove={(e) => {
          if (!last.current) return;
          const p = at(e);
          line(last.current, p);
          last.current = p;
        }}
        onPointerUp={() => {
          last.current = null;
          if (pad.current) toImage(pad.current, onChange);
        }}
        onPointerCancel={() => {
          last.current = null;
        }}
      />
      <button type="button" onClick={() => (blank(), pad.current && toImage(pad.current, onChange))}>{clearLabel}</button>
    </div>
  );
}

export function SignPanel() {
  const { signatures, signature, tool, signWidth, locale } = useStore(
    useShallow((s) => ({
      signatures: s.signatures,
      signature: s.signature,
      tool: s.tool,
      signWidth: s.signWidth,
      locale: s.locale,
    })),
  );
  const t = (k: Key) => translate(locale, k);
  return (
    <div className="sigpanel">
      <button onClick={() => useStore.setState({ signAdd: true })}>{t("sign.add")}</button>
      {signatures.length === 0 && <span className="soon">{t("sign.empty")}</span>}
      {signatures.map((png, i) => (
        <span key={i} className="sig">
          <Tip label={t("sign.use")}>
            <button aria-pressed={tool === "sign" && signature === i} onClick={() => pickSignature(i)}>
              <img src={prefix + png} alt={t("sign.use")} />
            </button>
          </Tip>
          <Tip label={t("sign.remove")}>
            <button className="x" aria-label={t("sign.remove")} onClick={() => removeSignature(i)}>×</button>
          </Tip>
        </span>
      ))}
      <label className="sigwidth">
        {t("sign.width")}
        <input type="range" min={40} max={400} value={signWidth} onChange={(e) => useStore.setState({ signWidth: Number(e.target.value) })} />
      </label>
    </div>
  );
}

export function SignAdd() {
  const open = useStore((s) => s.signAdd);
  const locale = useStore((s) => s.locale);
  const [img, setImg] = useState<HTMLImageElement | null>(null);
  const [clear, setClear] = useState(true);
  const [threshold, setThreshold] = useState(200);
  const [ink, setInk] = useState("#000000");
  const [tint, setTint] = useState(false);
  const [mode, setMode] = useState<Mode>("image");
  const [text, setText] = useState("");
  const [font, setFont] = useState(0);
  const canvas = useRef<HTMLCanvasElement>(null);
  const close = () => {
    setImg(null);
    setClear(true);
    setThreshold(200);
    setInk("#000000");
    setTint(false);
    setMode("image");
    setText("");
    setFont(0);
    useStore.setState({ signAdd: false });
  };
  const root = useDialog(open, close);

  useEffect(() => {
    if (mode === "type") text.trim() ? toImage(typedCanvas(text, FONTS[font]!), setImg) : setImg(null);
    else if (mode === "draw") setImg(null);
  }, [mode, text, font]);

  const out = useMemo((): HTMLCanvasElement | null => {
    if (!img) return null;
    const k = Math.min(1, MAX_SIDE / Math.max(img.naturalWidth, img.naturalHeight));
    const w = Math.max(1, Math.round(img.naturalWidth * k));
    const h = Math.max(1, Math.round(img.naturalHeight * k));
    const c = document.createElement("canvas");
    c.width = w;
    c.height = h;
    const g = c.getContext("2d", { willReadFrequently: true });
    if (!g) return null;
    g.drawImage(img, 0, 0, w, h);
    const data = g.getImageData(0, 0, w, h);
    if (clear) removeBackground(data.data, threshold);
    if (tint) recolor(data.data, hexRgb(ink));
    const b = (clear && cropBounds(data.data, w, h)) || [0, 0, w, h];
    g.putImageData(data, 0, 0);
    const cropped = document.createElement("canvas");
    cropped.width = b[2];
    cropped.height = b[3];
    cropped.getContext("2d")?.drawImage(c, b[0], b[1], b[2], b[3], 0, 0, b[2], b[3]);
    return cropped;
  }, [img, clear, threshold, tint, ink]);

  useEffect(() => {
    const view = canvas.current;
    if (!open || !out || !view) return;
    view.width = out.width;
    view.height = out.height;
    view.getContext("2d")?.drawImage(out, 0, 0);
  }, [out, open]);

  if (!open) return null;
  const t = (k: Key) => translate(locale, k);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("sign.add")}>
      <DialogHeader title={t("sign.add")} onClose={close} />
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (out) addSignature(out.toDataURL("image/png").slice(prefix.length));
        }}
      >
        <div role="tablist" className="actions">
          {(["image", "draw", "type"] as Mode[]).map((m) => (
            <button key={m} type="button" role="tab" aria-selected={mode === m} onClick={() => setMode(m)}>{t(`sign.mode.${m}`)}</button>
          ))}
        </div>
        {mode === "draw" && <DrawPad onChange={setImg} clearLabel={t("sign.clearDraw")} />}
        {mode === "type" && (
          <div>
            <input aria-label={t("sign.typeLabel")} placeholder={t("sign.typeLabel")} value={text} onChange={(e) => setText(e.target.value)} />
            <select aria-label={t("sign.font")} value={font} onChange={(e) => setFont(Number(e.target.value))}>
              {FONTS.map((_, i) => (
                <option key={i} value={i}>{i + 1}</option>
              ))}
            </select>
          </div>
        )}
        {mode === "image" && (
          <input
            type="file"
            aria-label={t("sign.file")}
            accept="image/png,image/jpeg"
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (!f) return;
              const url = URL.createObjectURL(f);
              const i = new Image();
              i.onload = () => {
                setImg(i);
                URL.revokeObjectURL(url);
              };
              i.onerror = () => URL.revokeObjectURL(url);
              i.src = url;
            }}
          />
        )}
        <label className="check">
          <input type="checkbox" checked={clear} onChange={(e) => setClear(e.target.checked)} />
          {t("sign.removeBg")}
        </label>
        {clear && (
          <label>
            {t("sign.threshold")}
            <input type="range" min={60} max={250} value={threshold} onChange={(e) => setThreshold(Number(e.target.value))} />
          </label>
        )}
        <label className="check">
          <input type="checkbox" checked={tint} onChange={(e) => setTint(e.target.checked)} />
          {t("sign.recolor")}
          <input type="color" aria-label={t("sign.recolor")} value={ink} onChange={(e) => (setInk(e.target.value), setTint(true))} />
        </label>
        <div className="sigpreview">{img ? <canvas ref={canvas} /> : <span className="soon">{t("sign.pick")}</span>}</div>
        <div className="actions">
          <button type="button" onClick={close}>{t("meta.cancel")}</button>
          <button type="submit" disabled={!img}>{t("meta.save")}</button>
        </div>
      </form>
    </div>
  );
}
