import { useEffect, useRef, useState } from "react";
import { commands, separator } from "../model/commands";
import { translate, type Key } from "../model/i18n";
import { activeProfile, menuOf } from "../model/profiles";
import { isMac, shortcutLabels } from "../model/shortcuts";
import { run, useStore } from "../state/store";
import { Tip } from "./Tooltip";

export function MenuBar() {
  const { settings, locale } = useStore();
  const [open, setOpen] = useState<string | null>(null);
  const bar = useRef<HTMLElement>(null);
  const t = (k: Key) => translate(locale, k);

  useEffect(() => {
    if (open === null) return;
    const onPointerDown = (e: PointerEvent) => {
      if (!bar.current?.contains(e.target as Node)) setOpen(null);
    };
    const close = () => setOpen(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(null);
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("blur", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <nav ref={bar} className="menubar" aria-label={t("settings.menu")}>
      {menuOf(activeProfile(settings)).map(([m, items]) => (
        <div key={m} className="menu" onPointerEnter={() => open !== null && setOpen(m)}>
          <button type="button" aria-haspopup="menu" aria-expanded={open === m} onClick={() => setOpen(open === m ? null : m)}>
            {t(`menu.${m}` as Key)}
          </button>
          {open === m && (
            <div role="menu" aria-label={t(`menu.${m}` as Key)} className="menu-items">
              {items.map((id, i) => {
                if (id === separator) return <hr key={`sep-${i}`} role="separator" />;
                const shortcuts = shortcutLabels(activeProfile(settings), id, isMac());
                const item = (
                  <button
                    key={id}
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setOpen(null);
                      run(id);
                    }}
                  >
                    {t(commands[id]!.label)}
                    {shortcuts.length > 0 && <span className="shortcut" aria-hidden="true">{shortcuts.join(", ")}</span>}
                  </button>
                );
                return shortcuts.length > 0 ? <Tip key={id} label={t(commands[id]!.label)} shortcuts={shortcuts}>{item}</Tip> : item;
              })}
            </div>
          )}
        </div>
      ))}
    </nav>
  );
}
