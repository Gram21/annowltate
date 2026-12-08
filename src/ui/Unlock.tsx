import { useEffect, useState } from "react";
import { translate } from "../model/i18n";
import { unlockDoc, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";

export function Unlock() {
  const unlock = useStore((s) => s.unlock);
  const locale = useStore((s) => s.locale);
  const [password, setPassword] = useState("");
  useEffect(() => setPassword(""), [unlock?.doc, unlock?.wrong]);
  const close = () => useStore.setState({ unlock: null });
  const root = useDialog(!!unlock, close);
  if (!unlock) return null;
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("unlock.title")}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void unlockDoc(unlock.doc, password);
        }}
      >
        <DialogHeader title={t("unlock.title")} onClose={close} />
        <p>{t("unlock.hint").replace("{}", unlock.name)}</p>
        {unlock.wrong && <p role="alert">{t("unlock.wrong")}</p>}
        <label>
          {t("unlock.password")}
          <input type="password" autoComplete="off" value={password} onChange={(e) => setPassword(e.target.value)} />
        </label>
        <div className="actions">
          <button type="button" onClick={() => useStore.setState({ unlock: null })}>{t("unlock.cancel")}</button>
          <button type="submit">{t("unlock.open")}</button>
        </div>
      </form>
    </div>
  );
}
