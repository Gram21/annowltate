import { Fragment, useEffect, useState } from "react";
import { formatDate, formatNumber, translate } from "../model/i18n";
import { saveMeta, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";

const fields = ["title", "author", "subject", "keywords"] as const;
const readOnly = ["creator", "producer", "creationDate", "modDate"] as const;

export function Meta() {
  const meta = useStore((s) => s.meta);
  const props = useStore((s) => s.props);
  const locale = useStore((s) => s.locale);
  const [draft, setDraft] = useState<string[]>([]);
  useEffect(() => setDraft(meta?.slice(0, 4) ?? []), [meta]);
  const close = () => useStore.setState({ meta: null, props: null });
  const root = useDialog(!!meta, close);
  if (!meta) return null;
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("cmd.metadata")}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          saveMeta(draft);
        }}
      >
        <DialogHeader title={t("cmd.metadata")} onClose={close} />
        {fields.map((f, i) => (
          <label key={f}>
            {t(`meta.${f}`)}
            <input value={draft[i] ?? ""} onChange={(e) => setDraft(draft.map((v, j) => (j === i ? e.target.value : v)))} />
          </label>
        ))}
        {readOnly.map((f, i) => (
          <label key={f}>
            {t(`meta.${f}`)}
            <input readOnly value={i >= 2 ? formatDate(locale, meta[i + 4] ?? "") : (meta[i + 4] ?? "")} />
          </label>
        ))}
        {props && (
          <dl>
            <dt>{t("props.version")}</dt><dd>{props.version}</dd>
            <dt>{t("props.pages")}</dt><dd>{formatNumber(locale, props.pages)}</dd>
            <dt>{t("props.pageSize")}</dt><dd>{props.firstPageSize ? props.firstPageSize.map((v) => formatNumber(locale, v)).join(" x ") : t("props.none")}</dd>
            <dt>{t("props.fileSize")}</dt><dd>{formatNumber(locale, props.fileSize)}</dd>
            <dt>{t("props.encrypted")}</dt><dd>{t(props.encrypted ? "props.yes" : "props.no")}</dd>
            <dt>{t("props.tagged")}</dt><dd>{t(props.tagged ? "props.yes" : "props.no")}</dd>
            <dt>{t("props.pdfa")}</dt><dd>{props.pdfa ? `PDF/A-${props.pdfa}` : t("props.none")}</dd>
            {props.conflicts.map((c) => (
              <Fragment key={c.field}>
                <dt>{t(`meta.${c.field}`)} ({t("meta.xmp")})</dt><dd>{c.xmp}</dd>
              </Fragment>
            ))}
          </dl>
        )}
        <div className="actions">
          <button type="button" onClick={() => useStore.setState({ meta: null, props: null })}>{t("meta.cancel")}</button>
          <button type="submit">{t("meta.save")}</button>
        </div>
      </form>
    </div>
  );
}
