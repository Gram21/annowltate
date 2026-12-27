import { useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { commands, needsDoc, ribbonStep, ribbonTabs } from "../model/commands";
import { formatNumber, translate, type Key } from "../model/i18n";
import { pageText, resolvePage } from "../model/labels";
import { activeProfile } from "../model/profiles";
import { isMac, shortcutLabels } from "../model/shortcuts";
import { applyPageAsk, cancelRedact, confirmRedact, flattenForm, setRedactFill, setRedactSanitize, useStore } from "../state/store";
import { CommandButton } from "./CommandButton";
import { SignPanel } from "./Signatures";
import { StylePanel } from "./StylePanel";
import { ViewModeMenu } from "./ViewModeMenu";

export function Ribbon() {
  const { active, docs, locale, zoom, settings, current, ribbon, ribbonHidden, setRibbonHidden, signed, flattenAsk, pageAsk, redactAsk, jumpTo } = useStore(
    useShallow((s) => ({
      active: s.active,
      docs: s.docs,
      locale: s.locale,
      zoom: s.zoom,
      settings: s.settings,
      current: s.current,
      ribbon: s.ribbon,
      ribbonHidden: s.ribbonHidden,
      setRibbonHidden: s.setRibbonHidden,
      signed: s.signed,
      flattenAsk: s.flattenAsk,
      pageAsk: s.pageAsk,
      redactAsk: s.redactAsk,
      jumpTo: s.jumpTo,
    })),
  );
  const [draft, setDraft] = useState<string | null>(null);
  const t = (k: Key) => translate(locale, k);
  const mac = isMac();
  const profile = activeProfile(settings);
  const shortcuts = (id: string) => shortcutLabels(profile, id, mac);
  const doc = active === null ? undefined : docs[active];
  const count = doc?.pages.length ?? 0;
  const groups = profile.ribbon?.[ribbon] ?? ribbonTabs.find((r) => r.id === ribbon)?.groups ?? [];

  const widget = (id: string) =>
    id === "@page" ? (
      <span key={id} className="pager">
        <input
          aria-label={t("page.number")}
          disabled={!doc}
          value={draft ?? (doc ? pageText(doc.labels ?? [], current) : "")}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => setDraft(null)}
          onKeyDown={(e) => {
            if (e.key !== "Enter") return;
            const n = doc ? resolvePage(draft ?? "", doc.labels ?? [], count) : undefined;
            if (n !== undefined) jumpTo(n);
            setDraft(null);
            e.currentTarget.blur();
          }}
        />
        <span className="total">/ {count || "–"}</span>
      </span>
    ) : (
      <span key={id} className="zoom">{formatNumber(locale, Math.round(zoom * 100))}%</span>
    );

  return (
    <>
      <header className="toolbar" aria-label={t("toolbar.main")}>
        {profile.toolbar.map((group, g) => (
          <div key={g} className="group">
            {group.map((id) =>
              id === "viewMode" ? (
                <ViewModeMenu key={id} disabled={!doc} shortcuts={shortcuts(id)} />
              ) : id.startsWith("@") ? (
                widget(id)
              ) : (
                <CommandButton key={id} id={id} disabled={needsDoc(id) && !doc} shortcuts={shortcuts(id)} />
              ),
            )}
          </div>
        ))}
      </header>
      <nav
        className="ribbon-tabs"
        role="tablist"
        aria-label={t("ribbon.list")}
        onKeyDown={(e) => {
          const next = ribbonStep(ribbon, e.key);
          if (!next) return;
          e.preventDefault();
          useStore.setState({ ribbon: next });
          document.getElementById(`ribbon-${next}`)?.focus();
        }}
      >
        {ribbonTabs.map((r) => (
          <button
            key={r.id}
            id={`ribbon-${r.id}`}
            role="tab"
            aria-selected={ribbon === r.id}
            aria-controls="ribbon-panel"
            tabIndex={ribbon === r.id ? 0 : -1}
            onClick={() => {
              useStore.setState({ ribbon: r.id });
              setRibbonHidden(false);
            }}
          >
            {t(r.label as Key)}
          </button>
        ))}
        <button className="ribbon-toggle" aria-expanded={!ribbonHidden} aria-controls="ribbon-panel" onClick={() => setRibbonHidden(!ribbonHidden)}>
          {t(ribbonHidden ? "ribbon.show" : "ribbon.hide")}
        </button>
      </nav>
      <div id="ribbon-panel" className="toolbar ribbon" hidden={ribbonHidden} role="tabpanel" aria-labelledby={`ribbon-${ribbon}`}>
        {groups.map((group, g) => (
          <div key={g} className="group">
            {group.map((id) => (
              <CommandButton key={id} id={id} disabled={needsDoc(id) && !doc} shortcuts={shortcuts(id)} />
            ))}
          </div>
        ))}
        {ribbon === "sign" && <SignPanel />}
        {ribbon === "annotate" && <StylePanel />}
        {ribbon === "forms" && !groups.length && <span className="soon">{t("ribbon.formsHint")}</span>}
        {redactAsk && redactAsk.doc === active && (
          <>
            <span className="soon">{t("redact.confirm")}</span>
            {signed[redactAsk.doc] && <span className="soon" role="alert">{t("redact.signed")}</span>}
            <label><input type="checkbox" checked={redactAsk.sanitize} onChange={(e) => setRedactSanitize(e.target.checked)} />{t("redact.sanitize")}</label>
            <label>{t("redact.fill")} <input type="color" value={settings.redactFill} onChange={(e) => setRedactFill(e.target.value)} /></label>
            <button onClick={() => void confirmRedact()}>{t("redact.apply")}</button>
            <button onClick={cancelRedact}>{t("unsaved.cancel")}</button>
          </>
        )}
        {pageAsk && (
          <form onSubmit={(e) => { e.preventDefault(); applyPageAsk(Number(new FormData(e.currentTarget).get("value"))); }}>
            <span className="soon">{t(commands[pageAsk]!.label)}</span>
            <input name="value" type="number" min={1} autoFocus aria-label={t("pageAsk.value")} />
            <button type="submit">{t("pageAsk.apply")}</button>
            <button type="button" onClick={() => useStore.setState({ pageAsk: null })}>{t("unsaved.cancel")}</button>
          </form>
        )}
        {ribbon === "forms" && flattenAsk !== null && flattenAsk === active && (
          <>
            <span className="soon">{t("flatten.confirm")}</span>
            <button onClick={() => flattenForm(flattenAsk)}>{t("flatten.apply")}</button>
            <button onClick={() => useStore.setState({ flattenAsk: null })}>{t("unsaved.cancel")}</button>
          </>
        )}
      </div>
    </>
  );
}
