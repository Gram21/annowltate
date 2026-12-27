import { useCallback, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { translate, type Key } from "../model/i18n";
import { hexToRgb, isMarkup, markupColor, styleColors, withColor, type AnnotationStyle, type MarkupKind, type Tool } from "../model/markup";
import { setMarkColor, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { Tip } from "./Tooltip";
import { useDialog } from "./useDialog";
import { useDismiss } from "./useDismiss";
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
    case null:
    case "select":
      return [];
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

const setStyle = (k: StyleKey, v: unknown) => {
  const { tool } = useStore.getState();
  if (k === "rgb" && isMarkup(tool)) return setMarkColor(tool, v as Rgb | null);
  useStore.setState((s) => ({ style: { ...s.style, [k]: v } as AnnotationStyle }));
};
const same = (current: Rgb | null | undefined, c: Rgb) => current != null && c.every((v, i) => v === current[i]);
const effectiveStyle = (style: AnnotationStyle, tool: Tool | null, marks: Partial<Record<MarkupKind, Rgb>> = {}): AnnotationStyle =>
  isMarkup(tool) ? { ...style, rgb: marks[tool] ?? markupColor[tool] } : style;
const percent = (o: number) => Math.round(o * 100);

function Row({ field, full, t, onPick }: { field: Field; full: boolean; t: (k: Key) => string; onPick?: () => void }) {
  const { style: raw, customColors, tool, markColors } = useStore(
    useShallow((s) => ({ style: s.style, customColors: s.customColors, tool: s.tool, markColors: s.settings.markColors })),
  );
  const style = effectiveStyle(raw, tool, markColors);
  const id = `style-${field}-${full ? "dialog" : "inline"}`;
  const key = fieldKey[field];
  const label = <span id={id} className="stylepanel-label">{t(fieldLabel[field])}</span>;
  const group = (children: React.ReactNode) => (
    <>
      {full && label}
      <div role="group" {...(full ? { "aria-labelledby": id } : { "aria-label": t(fieldLabel[field]) })} className="stylepanel-controls">
        {children}
      </div>
    </>
  );
  const pick = (v: unknown) => {
    setStyle(key, v);
    onPick?.();
  };
  const none = noneLabel[field];
  if (none) {
    const mark = isMarkup(tool) && field === "color";
    const value = style[key] as Rgb | null | undefined;
    const explicit = mark ? markColors?.[tool] : value;
    const palette: Rgb[] = full ? [...styleColors, ...customColors] : [...commonColors, ...customColors];
    return group(
      <>
        <button type="button" aria-pressed={explicit == null} onClick={() => pick(null)}>
          {t(none)}
          {mark && <span className="chip-swatch" style={{ background: `rgb(${markupColor[tool].join(",")})` }} />}
        </button>
        {palette.map((c) => (
          <Tip key={c.join()} label={`${t(fieldLabel[field])} ${c.join(", ")}`}>
            <button type="button" className="swatch" aria-pressed={same(value, c)} aria-label={`${t(fieldLabel[field])} ${c.join(", ")}`} style={{ background: `rgb(${c.join(",")})` }} onClick={() => pick(c)} />
          </Tip>
        ))}
      </>,
    );
  }
  if (!full) {
    const presets = field === "width" ? presetWidths : field === "opacity" ? presetOpacity : presetFontSizes;
    const current = field === "width" ? style.width : field === "opacity" ? style.opacity : style.fontSize ?? 12;
    return group(
      presets.map((p) => {
        const text = field === "opacity" ? `${percent(p)}%` : String(p);
        const pressed = field === "opacity" ? percent(current) === percent(p) : current === p;
        return (
          <button key={p} type="button" aria-pressed={pressed} aria-label={`${t(fieldLabel[field])} ${text}`} onClick={() => pick(p)}>{text}</button>
        );
      }),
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

function Value({ field }: { field: Field }) {
  const { style: raw, tool, markColors } = useStore(
    useShallow((s) => ({ style: s.style, tool: s.tool, markColors: s.settings.markColors })),
  );
  const style = effectiveStyle(raw, tool, markColors);
  const value = style[fieldKey[field]];
  if (field === "color" || field === "fill" || field === "border") {
    const c = value as Rgb | null | undefined;
    return <span className={c ? "chip-swatch" : "chip-swatch none"} style={c ? { background: `rgb(${c.join(",")})` } : undefined} />;
  }
  if (field === "opacity") return <span>{percent(style.opacity)}%</span>;
  return <span>{String(field === "width" ? style.width : style.fontSize ?? 12)}</span>;
}

function CustomColor({ t }: { t: (k: Key) => string }) {
  const customColors = useStore((s) => s.customColors);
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
            if (c) {
              useStore.setState({ customColors: withColor(palette, c).slice(styleColors.length) });
              setStyle("rgb", c);
            }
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
        <DialogHeader title={t("style.options")} onClose={onClose} />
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

/** REQ-ANN-45 REQ-FRM-140 */
export function StylePanel() {
  const { locale, tool } = useStore(useShallow((s) => ({ locale: s.locale, tool: s.tool })));
  const [more, setMore] = useState(false);
  const [open, setOpen] = useState<Field | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const t = (k: Key) => translate(locale, k);
  const fields = fieldsFor(tool);

  const closeChip = useCallback(() => setOpen(null), []);
  const restoreChip = useCallback(() => root.current?.querySelector<HTMLElement>('.chip[aria-expanded="true"]') ?? null, []);
  useDismiss(open !== null && !more, root, closeChip, { restoreFocus: restoreChip, stopEscape: true });

  return (
    <div ref={root} className="stylepanel stylepanel-bar" role="group" aria-label={t("style.options")}>
      {fields.map((f) => (
        <div key={f} className="chip-wrap">
          <button type="button" className="chip" aria-haspopup="true" aria-expanded={open === f} onClick={() => setOpen(open === f ? null : f)}>
            <span className="stylepanel-label">{t(fieldLabel[f])}</span>
            <Value field={f} />
          </button>
          {open === f && (
            <div className="chip-pop">
              <Row field={f} full={false} t={t} onPick={() => setOpen(null)} />
              <button type="button" className="stylepanel-more" aria-haspopup="dialog" onClick={() => setMore(true)}>{t("style.more")}</button>
            </div>
          )}
        </div>
      ))}
      {more && <StyleDialog fields={fields} t={t} onClose={() => setMore(false)} />}
    </div>
  );
}
