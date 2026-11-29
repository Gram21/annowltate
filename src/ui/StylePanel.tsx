import { useStore } from "../state/store";
import { translate, type Key } from "../model/i18n";
import { styleColors } from "../model/markup";

export function StylePanel() {
  const { style, locale } = useStore();
  const t = (k: Key) => translate(locale, k);
  const same = (current: number[] | null | undefined, c: number[]) => current != null && c.every((v, i) => v === current[i]);
  return (
    <div className="stylepanel">
      <button aria-pressed={style.rgb === null} onClick={() => useStore.setState({ style: { ...style, rgb: null } })}>{t("style.default")}</button>
      {styleColors.map((c) => (
        <button key={c.join()} className="swatch" aria-pressed={same(style.rgb, c)} title={t("style.color")} aria-label={`${t("style.color")} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => useStore.setState({ style: { ...style, rgb: c } })} />
      ))}
      <button aria-pressed={style.fill === null} onClick={() => useStore.setState({ style: { ...style, fill: null } })}>{t("style.noFill")}</button>
      {styleColors.map((c) => (
        <button key={`fill-${c.join()}`} className="swatch" aria-pressed={same(style.fill, c)} title={t("style.fill")} aria-label={`${t("style.fill")} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => useStore.setState({ style: { ...style, fill: c } })} />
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
        {t("style.opacity")}
        <input type="range" min={10} max={100} value={Math.round(style.opacity * 100)} onChange={(e) => useStore.setState({ style: { ...style, opacity: Number(e.target.value) / 100 } })} />
      </label>
    </div>
  );
}
