import { useRef } from "react";
import { useShallow } from "zustand/react/shallow";
import type { DocInfo } from "../model/doc";
import { translate, type Key } from "../model/i18n";
import { run, useStore } from "../state/store";
import { Annotations } from "./Annotations";
import { Icon } from "./icons";
import { Outline } from "./Outline";
import { Page } from "./Page";
import { useNearPages } from "./useNearPages";
import { useRevealCurrent } from "./useRevealCurrent";

const tabs = [
  ["thumbs", "view.grid", "panel.thumbs"],
  ["outline", "outline", "cmd.outline"],
  ["annotations", "annotations", "cmd.annotations"],
] as const;

export function Sidebar({ doc }: { doc: DocInfo }) {
  const { locale, current, sidebar, panel, picked, pickPage, dropPages, goPage } = useStore(
    useShallow((s) => ({
      locale: s.locale,
      current: s.current,
      sidebar: s.sidebar,
      panel: s.panel,
      picked: s.picked,
      pickPage: s.pickPage,
      dropPages: s.dropPages,
      goPage: s.goPage,
    })),
  );
  const sidebarEl = useRef<HTMLElement>(null);
  useRevealCurrent(sidebarEl, panel === "thumbs" ? current : null);
  const nearThumbs = useNearPages(sidebarEl, `${doc.id}-${doc.pages.length}-${sidebar}-${panel}`);
  const t = (k: Key) => translate(locale, k);

  return (
    <aside
      ref={sidebarEl}
      className={panel === "thumbs" ? "sidebar" : "sidebar outline-panel"}
      aria-label={t(panel === "thumbs" ? "panel.thumbs" : panel === "outline" ? "cmd.outline" : "cmd.annotations")}
    >
      <div className="sidebar-head">
        <div role="tablist" aria-label={t("sidebar.panels")}>
          {tabs.map(([id, icon, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              className="sidebar-tab"
              aria-selected={panel === id}
              aria-label={t(label)}
              title={t(label)}
              onClick={() => useStore.setState({ panel: id })}
            >
              <Icon name={icon} size={16} />
            </button>
          ))}
        </div>
        <button type="button" className="dialog-close" aria-label={t("sidebar.close")} title={t("sidebar.close")} onClick={() => run("sidebar")}>
          <Icon name="close" size={16} />
        </button>
      </div>
      {panel === "outline" ? (
        <Outline doc={doc.id} rev={doc.rev} empty={t("outline.none")} />
      ) : panel === "annotations" ? (
        <Annotations doc={doc.id} rev={doc.rev} t={t} />
      ) : (
        <>
          {doc.pages.map((p, i) => (
            <button
              key={`${doc.id}-${i}`}
              className={picked.pages.includes(i) ? "thumb sel" : i === current ? "thumb cur" : "thumb"}
              aria-pressed={picked.pages.includes(i)}
              aria-current={i === current ? "page" : undefined}
              draggable
              onClick={(e) => {
                pickPage(i, { toggle: e.metaKey || e.ctrlKey, range: e.shiftKey });
                goPage(i);
              }}
              onDragStart={(e) => {
                if (!picked.pages.includes(i)) pickPage(i, { toggle: false, range: false });
                e.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => {
                e.preventDefault();
                dropPages(i);
              }}
            >
              <Page doc={doc.id} rev={doc.rev} page={i} width={p.width} height={p.height} zoom={120 / p.width} active={nearThumbs === null || nearThumbs.has(i) || i === current} />
              <span>{i + 1}</span>
            </button>
          ))}
        </>
      )}
    </aside>
  );
}
