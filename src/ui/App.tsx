import { useEffect } from "react";
import { commands, defaultToolbar } from "../model/commands";
import { zoomIn, zoomOut } from "../model/zoom";
import { commandFor } from "../model/shortcuts";
import { translate, type Key } from "../model/i18n";
import { closeDoc, openDialog, subscribeDocs, useStore } from "../state/store";
import { Page } from "./Page";
import { TabBar } from "./TabBar";

export function App() {
  const { active, docs, locale, zoom, setZoom } = useStore();
  const t = (k: Key) => translate(locale, k);

  useEffect(subscribeDocs, []);

  useEffect(() => {
    const mac = /Mac/i.test(navigator.platform);
    const onKey = (e: KeyboardEvent) => {
      const cmd = commandFor(e, mac);
      if (!cmd) return;
      const s = useStore.getState();
      const i = s.tabs.findIndex((x) => x.id === s.active);
      const go = (d: number) => s.tabs.length && s.activate(s.tabs[(i + d + s.tabs.length) % s.tabs.length]!.id);
      e.preventDefault();
      if (cmd === "open") openDialog();
      else if (cmd === "closeTab") s.active !== null && closeDoc(s.active);
      else if (cmd === "zoomIn") s.setZoom(zoomIn(s.zoom));
      else if (cmd === "zoomOut") s.setZoom(zoomOut(s.zoom));
      else if (cmd === "nextTab") go(1);
      else if (cmd === "prevTab") go(-1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const doc = active === null ? undefined : docs[active];
  const actions: Record<string, () => void> = { open: openDialog };

  return (
    <div className="app">
      <header className="toolbar">
        {defaultToolbar.map((id) => (
          <button key={id} onClick={actions[id]}>{t(commands[id]!.label)}</button>
        ))}
        <button onClick={() => setZoom(zoomOut(zoom))}>−</button>
        <span>{Math.round(zoom * 100)}%</span>
        <button onClick={() => setZoom(zoomIn(zoom))}>+</button>
      </header>
      <TabBar />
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
