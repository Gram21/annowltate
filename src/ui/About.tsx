import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { useDialog } from "./useDialog";
import pkg from "../../package.json";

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
        <h3>annowltate</h3>
        <p>{t("about.version")} {pkg.version}</p>
        <p>{t("about.license")}</p>
        <div className="actions">
          <button type="submit">{t("about.close")}</button>
        </div>
      </form>
    </div>
  );
}
