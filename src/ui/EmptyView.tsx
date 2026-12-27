import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { translate, type Key } from "../model/i18n";
import { closeDoc, loadRecent, openRecent, run, useStore } from "../state/store";

export function EmptyView() {
  const { active, placeholders, relocate, locale } = useStore(
    useShallow((s) => ({
      active: s.active,
      placeholders: s.placeholders,
      relocate: s.relocate,
      locale: s.locale,
    })),
  );
  const [recent, setRecent] = useState<string[]>([]);
  useEffect(() => {
    if (active === null) void loadRecent().then(setRecent).catch(() => setRecent([]));
  }, [active]);
  const t = (k: Key) => translate(locale, k);
  const placeholder = active !== null ? placeholders[active] : undefined;

  if (active !== null && placeholder) {
    return (
      <div className="empty placeholder" role="status">
        {placeholder.missing ? (
          <>
            <p>{t("tab.missing")}</p>
            <p className="path">{placeholder.path}</p>
            <button className="primary" onClick={() => relocate(active)}>{t("tab.relocate")}</button>
            <button onClick={() => void closeDoc(active)}>{t("tab.close")}</button>
          </>
        ) : (
          <p>{t("tab.loading")}</p>
        )}
      </div>
    );
  }

  return (
    <div className="empty">
      <img src="/logo-mark.svg" alt="" width="96" height="96" />
      <p>{t("empty.hint")}</p>
      <button className="primary" onClick={() => run("open")}>{t("empty.open")}</button>
      {recent.length > 0 && (
        <ul className="recent">
          {recent.map((name, i) => (
            <li key={i}><button onClick={() => void openRecent(i)}>{name}</button></li>
          ))}
        </ul>
      )}
    </div>
  );
}
