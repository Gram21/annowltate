import { memo, useCallback, useMemo, useRef } from "react";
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

type ThumbProps = {
  doc: number;
  rev: number;
  page: number;
  width: number;
  height: number;
  selected: boolean;
  isCurrent: boolean;
  active: boolean;
  onClick: (page: number, toggle: boolean, range: boolean) => void;
  onDragStart: (page: number, selected: boolean) => void;
  onDrop: (page: number) => void;
};

const SidebarThumb = memo(function SidebarThumb({
  doc,
  rev,
  page,
  width,
  height,
  selected,
  isCurrent,
  active,
  onClick,
  onDragStart,
  onDrop,
}: ThumbProps) {
  return (
    <button
      className={selected ? "thumb sel" : isCurrent ? "thumb cur" : "thumb"}
      aria-pressed={selected}
      aria-current={isCurrent ? "page" : undefined}
      draggable
      onClick={(e) => onClick(page, e.metaKey || e.ctrlKey, e.shiftKey)}
      onDragStart={(e) => {
        onDragStart(page, selected);
        e.dataTransfer.effectAllowed = "move";
      }}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        onDrop(page);
      }}
    >
      <Page doc={doc} rev={rev} page={page} width={width} height={height} zoom={120 / width} active={active} />
      <span>{page + 1}</span>
    </button>
  );
});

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
  const pickedSet = useMemo(() => new Set(picked.pages), [picked.pages]);
  const onThumbClick = useCallback(
    (page: number, toggle: boolean, range: boolean) => {
      pickPage(page, { toggle, range });
      goPage(page);
    },
    [pickPage, goPage],
  );
  const onThumbDragStart = useCallback(
    (page: number, selected: boolean) => {
      if (!selected) pickPage(page, { toggle: false, range: false });
    },
    [pickPage],
  );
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
            <SidebarThumb
              key={`${doc.id}-${i}`}
              doc={doc.id}
              rev={doc.rev}
              page={i}
              width={p.width}
              height={p.height}
              selected={pickedSet.has(i)}
              isCurrent={i === current}
              active={nearThumbs === null || nearThumbs.has(i) || i === current}
              onClick={onThumbClick}
              onDragStart={onThumbDragStart}
              onDrop={dropPages}
            />
          ))}
        </>
      )}
    </aside>
  );
}
