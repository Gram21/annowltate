import { useCallback, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { commands } from "../model/commands";
import { translate, type Key } from "../model/i18n";
import { viewModes } from "../model/views";
import { run, useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";
import { handleMenuArrows, useDismiss } from "./useDismiss";

export function ViewModeMenu({ disabled, shortcuts }: { disabled: boolean; shortcuts: string[] }) {
  const { mode, locale } = useStore(useShallow((s) => ({ mode: s.mode, locale: s.locale })));
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const t = (k: Key) => translate(locale, k);

  const close = useCallback(() => setOpen(false), []);
  useDismiss(open, box, close);

  return (
    <span ref={box} className="menu viewmode">
      <Tip label={t("cmd.viewMode")} shortcuts={shortcuts}>
        <button className="icon" aria-haspopup="menu" aria-expanded={open} aria-label={t("cmd.viewMode")} disabled={disabled} onClick={() => setOpen(!open)}>
          <Icon name={`view.${mode}`} />
        </button>
      </Tip>
      {open && (
        <div role="menu" aria-label={t("cmd.viewMode")} className="menu-items" onKeyDown={(e) => handleMenuArrows(e)}>
          {viewModes.map((m) => (
            <button
              key={m}
              type="button"
              role="menuitemradio"
              aria-checked={m === mode}
              onClick={() => {
                setOpen(false);
                run(`view.${m}`);
              }}
            >
              <Icon name={`view.${m}`} />
              <span className="label">{t(commands[`view.${m}`]!.label)}</span>
            </button>
          ))}
        </div>
      )}
    </span>
  );
}
