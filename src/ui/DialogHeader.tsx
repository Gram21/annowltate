import { translate } from "../model/i18n";
import { useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";

export function DialogHeader({ title, onClose }: { title: string; onClose: () => void }) {
  const locale = useStore((s) => s.locale);
  const label = translate(locale, "dialog.close");
  return (
    <header className="dialog-header">
      <h2>{title}</h2>
      <Tip label={label}>
        <button type="button" className="dialog-close" aria-label={label} onClick={onClose}>
          <Icon name="close" size={16} />
        </button>
      </Tip>
    </header>
  );
}
