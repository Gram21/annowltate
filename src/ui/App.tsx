import { useEffect } from "react";
import { commands, defaultToolbar } from "../model/commands";
import { commandFor } from "../model/shortcuts";
import { translate, type Key } from "../model/i18n";
import { run, subscribeDocs, useStore } from "../state/store";
import { rows } from "../model/views";
import { Page } from "./Page";
import { TabBar } from "./TabBar";

export function App() {
  const { active, docs, locale, zoom, stale, theme, mode, current, openFromGrid } = useStore();
  const t = (k: Key) => translate(locale, k);

  useEffect(subscribeDocs, []);
  useEffect(() => {
    const root = document.documentElement;
    if (theme === "system") root.removeAttribute("data-theme");
    else root.dataset.theme = theme;
  }, [theme]);

  useEffect(() => {
    const mac = /Mac/i.test(navigator.platform);
    const onKey = (e: KeyboardEvent) => {
      const cmd = commandFor(e, mac);
      if (!cmd) return;
      e.preventDefault();
      run(cmd);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const doc = active === null ? undefined : docs[active];

  return (
    <div className="app">
      <header className="toolbar">
        {defaultToolbar.map((id) => (
          <button key={id} title={t(commands[id]!.label)} onClick={() => run(id)}>
            {commands[id]!.icon ?? t(commands[id]!.label)}
          </button>
        ))}
        <span>{Math.round(zoom * 100)}%</span>
      </header>
      <TabBar />
      {doc && stale[doc.id] && <div className="banner" role="status">{t("error.reload")}</div>}
      <main className="view">
        {doc ? (
          rows(mode, doc.pages.length, current, false).map((row, r) => (
            <div key={r} className={mode === "grid" ? "grid" : "row"}>
              {row.map((i) => {
                const p = doc.pages[i]!;
                const page = <Page key={`${doc.id}-${i}`} doc={doc.id} rev={doc.rev} page={i} width={p.width} height={p.height} zoom={mode === "grid" ? 0.25 : undefined} />;
                return mode === "grid" ? (
                  <button key={i} className="thumb" onClick={() => openFromGrid(i)}>{page}</button>
                ) : (
                  page
                );
              })}
            </div>
          ))
        ) : (
          <p>{t("empty.hint")}</p>
        )}
      </main>
    </div>
  );
}
