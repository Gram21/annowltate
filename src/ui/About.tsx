import { lazy, Suspense } from "react";
import { translate } from "../model/i18n";
import { openLink, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";
import pkg from "../../package.json";

const ThirdPartyNotices = lazy(() => import("./ThirdPartyNotices"));

export function About() {
  const open = useStore((s) => s.aboutOpen);
  const locale = useStore((s) => s.locale);
  const close = () => useStore.setState({ aboutOpen: false });
  const root = useDialog(open, close);
  if (!open) return null;
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("cmd.about")}>
      <form onSubmit={(e) => { e.preventDefault(); close(); }}>
        <DialogHeader title={t("cmd.about")} onClose={close} />
        <img src="/logo-mark.svg" alt="" width="64" height="64" />
        <h3>annowltate</h3>
        <p>{t("about.version")} {pkg.version}</p>
        <p>{t("about.license")}</p>
        <p>
          {t("about.source")}{" "}
          <button type="button" className="link" onClick={() => openLink(pkg.repository).catch(() => undefined)}>{pkg.repository}</button>
        </p>
        <h4>{t("about.notices")}</h4>
        <Suspense fallback={null}>
          <ThirdPartyNotices />
        </Suspense>
        <div className="actions">
          <button type="submit">{t("about.close")}</button>
        </div>
      </form>
    </div>
  );
}
