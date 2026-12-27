import { useShallow } from "zustand/react/shallow";
import { format, translate, type Key } from "../model/i18n";
import { dismissUpdate, installUpdate, useStore } from "../state/store";

export function UpdateBanner() {
  const { update, locale } = useStore(useShallow((s) => ({ update: s.update, locale: s.locale })));
  const t = (k: Key) => translate(locale, k);
  if (update.phase === "idle" || update.phase === "checking") return null;
  if (update.phase === "available") {
    return (
      <div className="banner" role="status">
        <span>{format(locale, "update.available", { version: update.version })}</span>
        <button type="button" onClick={() => void installUpdate()}>{t("update.install")}</button>
        <button type="button" onClick={dismissUpdate}>{t("update.later")}</button>
        {update.notes && (
          <details>
            <summary>{t("update.notes")}</summary>
            <pre>{update.notes}</pre>
          </details>
        )}
      </div>
    );
  }
  if (update.phase === "downloading") {
    return (
      <div className="banner" role="status">
        <span>{t("update.downloading")}</span>
        {update.progress !== null && <progress aria-label={t("update.downloading")} value={update.progress} max={1} />}
      </div>
    );
  }
  return (
    <div className="banner" role={update.phase === "error" ? "alert" : "status"}>
      <span>{t(update.phase === "error" ? "update.error" : "update.upToDate")}</span>
      <button type="button" onClick={dismissUpdate}>{t("update.close")}</button>
    </div>
  );
}
