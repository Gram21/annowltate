import { useEffect, useState } from "react";
import { translate } from "../model/i18n";
import { saveMeta, useStore } from "../state/store";
import { useDialog } from "./useDialog";

const fields = ["title", "author", "subject", "keywords"] as const;

export function Meta() {
  const meta = useStore((s) => s.meta);
  const locale = useStore((s) => s.locale);
  const [draft, setDraft] = useState<string[]>([]);
  useEffect(() => setDraft(meta ?? []), [meta]);
  const root = useDialog(!!meta, () => useStore.setState({ meta: null }));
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
        {fields.map((f, i) => (
          <label key={f}>
            {t(`meta.${f}`)}
            <input value={draft[i] ?? ""} onChange={(e) => setDraft(draft.map((v, j) => (j === i ? e.target.value : v)))} />
          </label>
        ))}
        <div className="actions">
          <button type="button" onClick={() => useStore.setState({ meta: null })}>{t("meta.cancel")}</button>
          <button type="submit">{t("meta.save")}</button>
        </div>
      </form>
    </div>
  );
}
