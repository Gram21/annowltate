import { useStore } from "../state/store";
import { translate, type Key } from "../model/i18n";
import { hexToRgb, styleColors, withColor } from "../model/markup";
import { useState } from "react";

export function StylePanel() {
  const { style, locale, customColors } = useStore();
  const [custom, setCustom] = useState("#ff8800");
  const palette = [...styleColors, ...customColors];
  const t = (k: Key) => translate(locale, k);
  const same = (current: number[] | null | undefined, c: number[]) => current != null && c.every((v, i) => v === current[i]);
  return (
    <div className="stylepanel">
      <button aria-pressed={style.rgb === null} onClick={() => useStore.setState({ style: { ...style, rgb: null } })}>{t("style.default")}</button>
      {palette.map((c) => (
        <button key={c.join()} className="swatch" aria-pressed={same(style.rgb, c)} title={t("style.color")} aria-label={`${t("style.color")} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => useStore.setState({ style: { ...style, rgb: c } })} />
      ))}
      <label>
        {t("style.custom")}
        <input type="color" value={custom} onChange={(e) => setCustom(e.target.value)} />
      </label>
      <button
        onClick={() => {
          const c = hexToRgb(custom);
          if (c) useStore.setState({ customColors: withColor(palette, c).slice(styleColors.length), style: { ...style, rgb: c } });
        }}
      >
        {t("style.addColor")}
      </button>
      <button aria-pressed={style.fill === null} onClick={() => useStore.setState({ style: { ...style, fill: null } })}>{t("style.noFill")}</button>
      {palette.map((c) => (
        <button key={`fill-${c.join()}`} className="swatch" aria-pressed={same(style.fill, c)} title={t("style.fill")} aria-label={`${t("style.fill")} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => useStore.setState({ style: { ...style, fill: c } })} />
      ))}
      <button aria-pressed={style.border === null} onClick={() => useStore.setState({ style: { ...style, border: null } })}>{t("style.noBorder")}</button>
      {palette.map((c) => (
        <button key={`border-${c.join()}`} className="swatch" aria-pressed={same(style.border, c)} title={t("style.border")} aria-label={`${t("style.border")} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => useStore.setState({ style: { ...style, border: c } })} />
      ))}
      <label>
        {t("style.width")}
        <select value={style.width} onChange={(e) => useStore.setState({ style: { ...style, width: Number(e.target.value) } })}>
          {[1, 2, 4, 8].map((w) => (
            <option key={w} value={w}>{w}</option>
          ))}
        </select>
      </label>
      <label>
        {t("style.fontSize")}
        <input type="number" min={4} max={200} value={style.fontSize ?? ""} placeholder="12" onChange={(e) => useStore.setState({ style: { ...style, fontSize: e.target.value === "" ? undefined : Number(e.target.value) } })} />
      </label>
      <label>
        {t("style.opacity")}
        <input type="range" min={10} max={100} value={Math.round(style.opacity * 100)} onChange={(e) => useStore.setState({ style: { ...style, opacity: Number(e.target.value) / 100 } })} />
      </label>
    </div>
  );
}
