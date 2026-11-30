import { useState } from "react";
import { useStore } from "../state/store";
import { translate, type Key } from "../model/i18n";
import { hexToRgb, styleColors, withColor, type AnnotationStyle, type Tool } from "../model/markup";
import { useDialog } from "./useDialog";
import { Tip } from "./Tooltip";
import "./StylePanel.css";

type Rgb = [number, number, number];
type Field = "color" | "fill" | "border" | "width" | "opacity" | "fontSize";
type StyleKey = keyof AnnotationStyle;

const fieldKey: Record<Field, StyleKey> = { color: "rgb", fill: "fill", border: "border", width: "width", opacity: "opacity", fontSize: "fontSize" };
const fieldLabel: Record<Field, Key> = { color: "style.color", fill: "style.fill", border: "style.border", width: "style.width", opacity: "style.opacity", fontSize: "style.fontSize" };
const noneLabel: Partial<Record<Field, Key>> = { color: "style.default", fill: "style.noFill", border: "style.noBorder" };
const commonColors: Rgb[] = styleColors.slice(0, 8);
const presetWidths = [1, 2, 4, 8];
const presetOpacity = [0.25, 0.5, 1];
const presetFontSizes = [10, 12, 18];

export function fieldsFor(tool: Tool | null): Field[] {
  switch (tool) {
    case "highlight":
    case "underline":
    case "strikeout":
      return ["color"];
    case "note":
      return ["color", "opacity"];
    case "freetext":
      return ["color", "border", "fontSize"];
    case "style":
      return ["color", "fill", "border", "width", "opacity", "fontSize"];
    default:
      return ["color", "width", "opacity"];
  }
}

const setStyle = (k: StyleKey, v: unknown) => useStore.setState((s) => ({ style: { ...s.style, [k]: v } as AnnotationStyle }));
const same = (current: Rgb | null | undefined, c: Rgb) => current != null && c.every((v, i) => v === current[i]);
const percent = (o: number) => Math.round(o * 100);

function Row({ field, full, t }: { field: Field; full: boolean; t: (k: Key) => string }) {
  const { style, customColors } = useStore();
  const id = `style-${field}-${full ? "dialog" : "inline"}`;
  const key = fieldKey[field];
  const label = <span id={id} className="stylepanel-label">{t(fieldLabel[field])}</span>;
  const none = noneLabel[field];
  if (none) {
    const value = style[key] as Rgb | null | undefined;
    const palette: Rgb[] = full ? [...styleColors, ...customColors] : [...commonColors, ...customColors];
    return (
      <>
        {label}
        <div role="group" aria-labelledby={id} className="stylepanel-controls">
          <button type="button" aria-pressed={value == null} onClick={() => setStyle(key, null)}>{t(none)}</button>
          {palette.map((c) => (
            <Tip key={c.join()} label={`${t(fieldLabel[field])} ${c.join(", ")}`}>
              <button type="button" className="swatch" aria-pressed={same(value, c)} aria-label={`${t(fieldLabel[field])} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => setStyle(key, c)} />
            </Tip>
          ))}
        </div>
      </>
    );
  }
  if (!full) {
    const presets = field === "width" ? presetWidths : field === "opacity" ? presetOpacity : presetFontSizes;
    const current = field === "width" ? style.width : field === "opacity" ? style.opacity : style.fontSize ?? 12;
    return (
      <>
        {label}
        <div role="group" aria-labelledby={id} className="stylepanel-controls">
          {presets.map((p) => {
            const text = field === "opacity" ? `${percent(p)}%` : String(p);
            const pressed = field === "opacity" ? percent(current) === percent(p) : current === p;
            return (
              <button key={p} type="button" aria-pressed={pressed} aria-label={`${t(fieldLabel[field])} ${text}`} onClick={() => setStyle(key, p)}>{text}</button>
            );
          })}
        </div>
      </>
    );
  }
  if (field === "width") {
    return (
      <>
        {label}
        <input aria-labelledby={id} type="number" min={1} max={20} step={0.5} value={style.width} onChange={(e) => Number(e.target.value) > 0 && setStyle(key, Number(e.target.value))} />
      </>
    );
  }
  if (field === "opacity") {
    return (
      <>
        {label}
        <input aria-labelledby={id} type="range" min={10} max={100} value={percent(style.opacity)} onChange={(e) => setStyle(key, Number(e.target.value) / 100)} />
      </>
    );
  }
  return (
    <>
      {label}
      <input aria-labelledby={id} type="number" min={4} max={200} value={style.fontSize ?? ""} placeholder="12" onChange={(e) => setStyle(key, e.target.value === "" ? undefined : Number(e.target.value))} />
    </>
  );
}

function CustomColor({ t }: { t: (k: Key) => string }) {
  const { style, customColors } = useStore();
  const [custom, setCustom] = useState("#ff8800");
  const palette: Rgb[] = [...styleColors, ...customColors];
  return (
    <>
      <span id="style-custom" className="stylepanel-label">{t("style.custom")}</span>
      <div className="stylepanel-controls">
        <input aria-labelledby="style-custom" type="color" value={custom} onChange={(e) => setCustom(e.target.value)} />
        <button
          type="button"
          onClick={() => {
            const c = hexToRgb(custom);
            if (c) useStore.setState({ customColors: withColor(palette, c).slice(styleColors.length), style: { ...style, rgb: c } });
          }}
        >
          {t("style.addColor")}
        </button>
      </div>
    </>
  );
}

function StyleDialog({ fields, t, onClose }: { fields: Field[]; t: (k: Key) => string; onClose: () => void }) {
  const root = useDialog(true, onClose);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("style.options")}>
      <div className="stylepanel stylepanel-dialog">
        {fields.map((f) => (
          <Row key={f} field={f} full t={t} />
        ))}
        {fields.includes("color") && <CustomColor t={t} />}
        <div className="actions">
          <button type="button" onClick={onClose}>{t("settings.close")}</button>
        </div>
      </div>
    </div>
  );
}

export function StylePanel() {
  const { locale, tool } = useStore();
  const [more, setMore] = useState(false);
  const t = (k: Key) => translate(locale, k);
  const fields = fieldsFor(tool);
  return (
    <div className="stylepanel" role="group" aria-label={t("style.options")}>
      {fields.map((f) => (
        <Row key={f} field={f} full={false} t={t} />
      ))}
      <button type="button" className="stylepanel-more" aria-haspopup="dialog" onClick={() => setMore(true)}>{t("style.more")}</button>
      {more && <StyleDialog fields={fields} t={t} onClose={() => setMore(false)} />}
    </div>
  );
}
