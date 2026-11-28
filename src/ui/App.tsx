import { useEffect } from "react";
import { commands, defaultToolbar } from "../model/commands";
import { translate, type Key } from "../model/i18n";
import { closeDoc, openDialog, subscribeDocs, useStore } from "../state/store";
import { Page } from "./Page";

export function App() {
  const { tabs, active, docs, locale, activate } = useStore();
  const t = (k: Key) => translate(locale, k);

  useEffect(subscribeDocs, []);

  const doc = active === null ? undefined : docs[active];
  const actions: Record<string, () => void> = { open: openDialog };

  return (
    <div className="app">
      <header className="toolbar">
        {defaultToolbar.map((id) => (
          <button key={id} onClick={actions[id]}>{t(commands[id]!.label)}</button>
        ))}
      </header>
      <nav className="tabs">
        {tabs.map((tab) => (
          <span key={tab.id} className={tab.id === active ? "tab active" : "tab"} onClick={() => activate(tab.id)}>
            {tab.title}
            <button
              aria-label={t("tab.close")}
              onClick={(e) => {
                e.stopPropagation();
                closeDoc(tab.id);
              }}
            >×</button>
          </span>
        ))}
      </nav>
      <main className="view">
        {doc ? (
          doc.pages.map((p, i) => <Page key={`${doc.id}-${doc.rev}-${i}`} doc={doc.id} rev={doc.rev} page={i} width={p.width} height={p.height} />)
        ) : (
          <p>{t("empty.hint")}</p>
        )}
      </main>
    </div>
  );
}
