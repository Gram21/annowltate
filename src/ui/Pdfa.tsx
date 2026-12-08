import { translate, type Key } from "../model/i18n";
import { convertPdfa, setPdfaLevel, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";

export function Pdfa() {
  const pdfa = useStore((s) => s.pdfa);
  const locale = useStore((s) => s.locale);
  const close = () => useStore.setState({ pdfa: null });
  const root = useDialog(!!pdfa, close);
  if (!pdfa) return null;
  const t = (k: Key) => translate(locale, k);
  const level = pdfa.unicode ? "PDF/A-2u" : "PDF/A-2b";
  const named = (k: Key) => t(k).replace("{}", level);
  const label = (code: string) => translate(locale, `pdfa.${code}` as Key) ?? code;
  const hard = pdfa.blockers.filter((b) => !b.removable);
  const fixes = pdfa.blockers.filter((b) => b.removable);
  const list = (items: typeof pdfa.blockers) => (
    <ul>
      {items.map((b, i) => (
        <li key={i}>
          {label(b.code)}
          {b.detail && ` (${b.detail})`}
          {b.page !== null && `, ${t("pdfa.page").replace("{}", String(b.page + 1))}`}
        </li>
      ))}
    </ul>
  );
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("cmd.pdfaCheck")}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void convertPdfa(hard.length > 0, pdfa.error === "signature.rewrite");
        }}
      >
        <DialogHeader title={t("cmd.pdfaCheck")} onClose={close} />
        {pdfa.removed ? (
          <>
            <p>{named("pdfa.done")}</p>
            {pdfa.removed.length > 0 && (
              <>
                <p>{t("pdfa.removed")}</p>
                <ul>{pdfa.removed.map((c) => <li key={c}>{label(c)}</li>)}</ul>
              </>
            )}
          </>
        ) : hard.length > 0 ? (
          <>
            <p>{named("pdfa.blockers")}</p>
            {list(hard)}
            {!pdfa.ghostscript && !pdfa.unicode && <p>{t("pdfa.noGs")}</p>}
          </>
        ) : (
          <>
            <p>{named("pdfa.ready")}</p>
            {fixes.length > 0 && (
              <>
                <p>{t("pdfa.fixes")}</p>
                {list(fixes)}
              </>
            )}
          </>
        )}
        {!pdfa.removed && (
          <fieldset>
            <legend>{t("pdfa.level")}</legend>
            <label>
              <input type="radio" name="pdfa-level" checked={!pdfa.unicode} onChange={() => setPdfaLevel(false)} /> {t("pdfa.level2b")}
            </label>{" "}
            <label>
              <input type="radio" name="pdfa-level" checked={pdfa.unicode} onChange={() => setPdfaLevel(true)} /> {t("pdfa.level2u")}
            </label>
          </fieldset>
        )}
        {pdfa.error && <p role="alert">{translate(locale, pdfa.error as Key) ?? `${t("pdfa.failed")} (${pdfa.error})`}</p>}
        <div className="actions">
          <button type="button" autoFocus onClick={close}>{pdfa.removed ? t("pdfa.close") : t("meta.cancel")}</button>
          {!pdfa.removed && (hard.length === 0 || (pdfa.ghostscript && !pdfa.unicode)) && (
            <button type="submit">{pdfa.error === "signature.rewrite" ? t("pdfa.convertAnyway") : hard.length > 0 ? t("pdfa.convertGs") : t("pdfa.convert")}</button>
          )}
        </div>
      </form>
    </div>
  );
}
