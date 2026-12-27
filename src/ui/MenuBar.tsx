import { useCallback, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { commands, needsDoc, separator } from "../model/commands";
import { translate, type Key } from "../model/i18n";
import { activeProfile, menuOf } from "../model/profiles";
import { isMac, shortcutLabels } from "../model/shortcuts";
import { run, useStore } from "../state/store";
import { Tip } from "./Tooltip";
import { handleMenuArrows, useDismiss } from "./useDismiss";

export function MenuBar() {
  const { settings, locale, hasDoc } = useStore(
    useShallow((s) => ({
      settings: s.settings,
      locale: s.locale,
      hasDoc: s.active !== null && !!s.docs[s.active],
    })),
  );
  const [open, setOpen] = useState<string | null>(null);
  const bar = useRef<HTMLElement>(null);
  const t = (k: Key) => translate(locale, k);
  const profile = activeProfile(settings);
  const mac = isMac();

  const close = useCallback(() => setOpen(null), []);
  useDismiss(open !== null, bar, close);

  return (
    <nav ref={bar} className="menubar" aria-label={t("settings.menu")}>
      {menuOf(profile).map(([m, items]) => (
        <div key={m} className="menu" onPointerEnter={() => open !== null && setOpen(m)}>
          <button type="button" aria-haspopup="menu" aria-expanded={open === m} onClick={() => setOpen(open === m ? null : m)}>
            {t(`menu.${m}` as Key)}
          </button>
          {open === m && (
            <div role="menu" aria-label={t(`menu.${m}` as Key)} className="menu-items" onKeyDown={(e) => handleMenuArrows(e)}>
              {items.map((id, i) => {
                if (id === separator) return <hr key={`sep-${i}`} role="separator" />;
                const shortcuts = shortcutLabels(profile, id, mac);
                const item = (
                  <button
                    key={id}
                    type="button"
                    role="menuitem"
                    disabled={needsDoc(id) && !hasDoc}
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
