import { translate, type Key } from "../model/i18n";
import { useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";

export function Xmp() {
  const xmp = useStore((s) => s.xmp);
  const locale = useStore((s) => s.locale);
  const close = () => useStore.setState({ xmp: null });
  const root = useDialog(xmp !== null, close);
  if (xmp === null) return null;
  const t = (k: Key) => translate(locale, k);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("cmd.showXmp")}>
      <form>
        <DialogHeader title={t("cmd.showXmp")} onClose={close} />
        <textarea className="xmp" readOnly rows={24} aria-label={t("cmd.showXmp")} value={xmp || t("props.none")} />
        <div className="actions">
          <button type="button" autoFocus onClick={close}>{t("xmp.close")}</button>
        </div>
      </form>
    </div>
  );
}
