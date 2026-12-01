import { useEffect, useRef, useState } from "react";
import { commands } from "../model/commands";
import { translate } from "../model/i18n";
import { viewModes } from "../model/views";
import { run, useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";

export function ViewModeMenu({ disabled, shortcuts }: { disabled: boolean; shortcuts: string[] }) {
  const { mode, locale } = useStore();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    const close = () => setOpen(false);
    window.addEventListener("pointerdown", onDown, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", close);
    };
  }, [open]);

  return (
    <span ref={box} className="menu viewmode">
      <Tip label={t("cmd.viewMode")} shortcuts={shortcuts}>
        <button className="icon" aria-haspopup="menu" aria-expanded={open} aria-label={t("cmd.viewMode")} disabled={disabled} onClick={() => setOpen(!open)}>
          <Icon name={`view.${mode}`} />
        </button>
      </Tip>
      {open && (
        <div role="menu" aria-label={t("cmd.viewMode")} className="menu-items">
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
