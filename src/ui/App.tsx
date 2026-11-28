import { useEffect } from "react";
import { commands, defaultToolbar } from "../model/commands";
import { zoomIn, zoomOut } from "../model/zoom";
import { translate, type Key } from "../model/i18n";
import { openDialog, subscribeDocs, useStore } from "../state/store";
import { Page } from "./Page";
import { TabBar } from "./TabBar";

export function App() {
  const { active, docs, locale, zoom, setZoom } = useStore();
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
