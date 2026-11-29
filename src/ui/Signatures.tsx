import { useEffect, useRef, useState } from "react";
import { hexRgb, opaqueBounds, recolor, removeBackground } from "../model/signature";
import { translate, type Key } from "../model/i18n";
import { addSignature, pickSignature, removeSignature, useStore } from "../state/store";

const MAX_SIDE = 800;
const prefix = "data:image/png;base64,";

export function SignPanel() {
  const { signatures, signature, tool, signWidth, locale } = useStore();
  const t = (k: Key) => translate(locale, k);
  return (
    <div className="sigpanel">
      <button onClick={() => useStore.setState({ signAdd: true })}>{t("sign.add")}</button>
      {signatures.length === 0 && <span className="soon">{t("sign.empty")}</span>}
      {signatures.map((png, i) => (
        <span key={i} className="sig">
          <button aria-pressed={tool === "sign" && signature === i} title={t("sign.use")} onClick={() => pickSignature(i)}>
            <img src={prefix + png} alt={t("sign.use")} />
          </button>
          <button className="x" title={t("sign.remove")} aria-label={t("sign.remove")} onClick={() => removeSignature(i)}>×</button>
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
  const canvas = useRef<HTMLCanvasElement>(null);
  const close = () => (setImg(null), useStore.setState({ signAdd: false }));
  const render = (): HTMLCanvasElement | null => {
    if (!img) return null;
    const k = Math.min(1, MAX_SIDE / Math.max(img.naturalWidth, img.naturalHeight));
    const w = Math.max(1, Math.round(img.naturalWidth * k));
    const h = Math.max(1, Math.round(img.naturalHeight * k));
    const c = document.createElement("canvas");
    c.width = w;
    c.height = h;
    const g = c.getContext("2d", { willReadFrequently: true })!;
    g.drawImage(img, 0, 0, w, h);
    const data = g.getImageData(0, 0, w, h);
    if (clear) removeBackground(data.data, threshold);
    if (tint) recolor(data.data, hexRgb(ink));
    const b = (clear && opaqueBounds(data.data, w, h)) || [0, 0, w, h];
    g.putImageData(data, 0, 0);
    const out = document.createElement("canvas");
    out.width = b[2];
    out.height = b[3];
    out.getContext("2d")!.drawImage(c, b[0], b[1], b[2], b[3], 0, 0, b[2], b[3]);
    return out;
  };
  useEffect(() => {
    const out = render();
    const view = canvas.current;
    if (!out || !view) return;
    view.width = out.width;
    view.height = out.height;
    view.getContext("2d")!.drawImage(out, 0, 0);
  });
  if (!open) return null;
  const t = (k: Key) => translate(locale, k);
  return (
    <div className="metabox" role="dialog" aria-label={t("sign.add")}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          const out = render();
          if (out) addSignature(out.toDataURL("image/png").slice(prefix.length));
        }}
        onKeyDown={(e) => e.key === "Escape" && close()}
      >
        <input
          type="file"
          accept="image/png,image/jpeg"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (!f) return;
            const url = URL.createObjectURL(f);
            const i = new Image();
            i.onload = () => (setImg(i), URL.revokeObjectURL(url));
            i.src = url;
          }}
        />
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
          <input type="color" value={ink} onChange={(e) => (setInk(e.target.value), setTint(true))} />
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
