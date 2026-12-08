import { useState } from "react";
import { translate, type Key } from "../model/i18n";
import { parseRanges, perSheetChoices, printPages, printSequence, type Duplex, type Margins, type Orientation, type PageSource, type Parity, type PerSheet, type PrintOptions } from "../model/print";
import { startPrint, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";

type Ask = { doc: number; opts: PrintOptions; picked: number[]; current: number };

const close = () => useStore.setState({ printAsk: null });

/** REQ-VIW-381 */
export function PrintDialog() {
  const ask = useStore((s) => s.printAsk);
  return ask ? <PrintForm ask={ask} /> : null;
}

/** REQ-VIW-387 REQ-VIW-388 REQ-VIW-389 */
function PrintForm({ ask }: { ask: Ask }) {
  const locale = useStore((s) => s.locale);
  const count = useStore((s) => s.docs[ask.doc]?.pages.length ?? 0);
  const [o, setO] = useState(ask.opts);
  const root = useDialog(true, close);
  const t = (k: Key) => translate(locale, k);
  const set = <K extends keyof PrintOptions>(k: K, v: PrintOptions[K]) => setO((x) => ({ ...x, [k]: v }));
  const total = printSequence(printPages(o, count, ask.picked, ask.current), o.copies, o.collate).length;
  const sheetsCount = Math.ceil(total / o.perSheet);
  const badRange = o.source === "range" && parseRanges(o.range, count) === null;
  const scaleMode = o.scale === "fit" || o.scale === "actual" ? o.scale : "custom";
  const source = (k: PageSource, label: string) => (
    <label><input type="radio" name="source" checked={o.source === k} onChange={() => set("source", k)} />{label}</label>
  );
  return (
    <div ref={root} className="metabox" role="dialog" aria-label={t("print.title")}>
      <DialogHeader title={t("print.title")} onClose={close} />
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (total > 0 && !badRange) startPrint(ask.doc, o, ask.picked, ask.current);
        }}
      >
        <fieldset>
          <legend>{t("print.pages")}</legend>
          {source("all", t("print.source.all").replace("{}", String(count)))}
          {source("current", t("print.source.current").replace("{}", String(ask.current + 1)))}
          {source("selected", t("print.source.selected").replace("{}", String(ask.picked.length || 1)))}
          {source("range", t("print.source.range"))}
          {o.source === "range" && (
            <input aria-label={t("print.range.input")} placeholder="1-3,5,8-" value={o.range} onChange={(e) => set("range", e.target.value)} />
          )}
          {badRange && <span role="alert">{t("print.range.invalid").replace("{}", String(count))}</span>}
        </fieldset>
        <label>
          {t("print.parity")}
          <select value={o.parity} onChange={(e) => set("parity", e.target.value as Parity)}>
            <option value="all">{t("print.parity.all")}</option>
            <option value="odd">{t("print.parity.odd")}</option>
            <option value="even">{t("print.parity.even")}</option>
          </select>
        </label>
        <label><input type="checkbox" checked={o.reverse} onChange={(e) => set("reverse", e.target.checked)} />{t("print.reverse")}</label>
        <label>
          {t("print.copies")}
          <input type="number" min={1} max={999} value={o.copies} onChange={(e) => set("copies", Math.max(1, Math.min(999, Number(e.target.value) || 1)))} />
        </label>
        <label><input type="checkbox" checked={o.collate} onChange={(e) => set("collate", e.target.checked)} />{t("print.collate")}</label>
        <label>
          {t("print.perSheet")}
          <select value={o.perSheet} onChange={(e) => set("perSheet", Number(e.target.value) as PerSheet)}>
            {perSheetChoices.map((n) => <option key={n} value={n}>{n}</option>)}
          </select>
        </label>
        <label>
          {t("print.orientation")}
          <select value={o.orientation} onChange={(e) => set("orientation", e.target.value as Orientation)}>
            <option value="auto">{t("print.orientation.auto")}</option>
            <option value="portrait">{t("print.orientation.portrait")}</option>
            <option value="landscape">{t("print.orientation.landscape")}</option>
          </select>
        </label>
        <label>
          {t("print.scale")}
          <select value={scaleMode} onChange={(e) => set("scale", e.target.value === "custom" ? 100 : (e.target.value as "fit" | "actual"))}>
            <option value="fit">{t("print.scale.fit")}</option>
            <option value="actual">{t("print.scale.actual")}</option>
            <option value="custom">{t("print.scale.custom")}</option>
          </select>
        </label>
        {scaleMode === "custom" && (
          <label>
            {t("print.percent")}
            <input type="number" min={10} max={400} value={typeof o.scale === "number" ? o.scale : 100} onChange={(e) => set("scale", Math.max(10, Math.min(400, Number(e.target.value) || 100)))} />
          </label>
        )}
        <label>
          {t("print.margins")}
          <select value={o.margins} onChange={(e) => set("margins", e.target.value as Margins)}>
            <option value="none">{t("print.margins.none")}</option>
            <option value="narrow">{t("print.margins.narrow")}</option>
            <option value="default">{t("print.margins.default")}</option>
            <option value="wide">{t("print.margins.wide")}</option>
          </select>
        </label>
        <label><input type="checkbox" checked={o.annotations} onChange={(e) => set("annotations", e.target.checked)} />{t("print.annotations")}</label>
        <label><input type="checkbox" checked={o.grayscale} onChange={(e) => set("grayscale", e.target.checked)} />{t("print.grayscale")}</label>
        <label>
          {t("print.duplex")}
          <select value={o.duplex} onChange={(e) => set("duplex", e.target.value as Duplex)}>
            <option value="off">{t("print.duplex.off")}</option>
            <option value="long">{t("print.duplex.long")}</option>
            <option value="short">{t("print.duplex.short")}</option>
          </select>
        </label>
        {o.duplex !== "off" && <small>{t("print.duplex.hint")}</small>}
        <p role="status">{t("print.summary").replace("{}", String(total)).replace("{}", String(sheetsCount))}</p>
        <div className="actions">
          <button type="submit" disabled={total === 0 || badRange}>{t("cmd.print")}</button>
          <button type="button" onClick={close}>{t("unsaved.cancel")}</button>
        </div>
      </form>
    </div>
  );
}
