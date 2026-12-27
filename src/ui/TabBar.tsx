import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { useShallow } from "zustand/react/shallow";
import { labelInk } from "../model/contrast";
import { translate, type Key } from "../model/i18n";
import { dropTargetAt, tabLabel } from "../model/tabs";
import { closeDoc, detachTab, useStore } from "../state/store";
import { Icon } from "./icons";
import { TabContextMenus, type TabMenuState } from "./TabContextMenus";
import { Tip } from "./Tooltip";
import { useDismiss } from "./useDismiss";

export function TabBar() {
  const { dirty, reloaded, tabs, groups, active, locale, activate, pin, groupTab, ungroupTab, ungroupAll, toggle, drop, sortTabs, renameTab, detachedWindow } = useStore(
    useShallow((s) => ({
      dirty: s.dirty,
      reloaded: s.reloaded,
      tabs: s.tabs,
      groups: s.groups,
      active: s.active,
      locale: s.locale,
      activate: s.activate,
      pin: s.pin,
      groupTab: s.groupTab,
      ungroupTab: s.ungroupTab,
      ungroupAll: s.ungroupAll,
      toggle: s.toggle,
      drop: s.drop,
      sortTabs: s.sortTabs,
      renameTab: s.renameTab,
      detachedWindow: s.detachedWindow,
    })),
  );
  const t = (k: Key) => translate(locale, k);
  const [menu, setMenu] = useState<TabMenuState | null>(null);
  const [sub, setSub] = useState(false);
  const [mark, setMark] = useState<{ id: number; after: boolean; outside: boolean } | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  const renameId = useRef<number | null>(null);
  const refocus = useRef<number | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const navRef = useRef<HTMLElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const dragCleanup = useRef<(() => void) | null>(null);
  const suppressClick = useRef(false);

  const menuTab = tabs.find((x) => x.id === menu?.tabId);
  const menuGroup = groups.find((g) => g.id === menu?.group);

  const dismiss = useCallback((restoreFocus: boolean) => {
    setMenu(null);
    if (restoreFocus) opener.current?.focus();
  }, []);

  useDismiss(menu !== null, menuRef, dismiss, { closeOnTab: true });

  useEffect(() => () => dragCleanup.current?.(), []);

  useEffect(() => {
    if (renaming !== null || refocus.current === null) return;
    document.querySelector<HTMLElement>(`[data-tab="${refocus.current}"] .tab-select`)?.focus();
    refocus.current = null;
  }, [renaming]);

  useEffect(() => {
    if (menu) menuRef.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
  }, [menu]);

  const openMenu = (el: HTMLElement, tabId: number, group?: string) => {
    const r = el.getBoundingClientRect();
    opener.current = group ? el : el.querySelector<HTMLElement>(".tab-select");
    setMenu({ tabId, x: r.left, y: r.bottom, group });
  };
  const openAreaMenu = (e: { clientX: number; clientY: number }) => {
    opener.current = null;
    setSub(false);
    setMenu({ tabId: -1, x: e.clientX, y: e.clientY, bg: true });
  };

  const targetAt = (x: number, y: number, draggedId: number, outside: boolean): { id: number; after: boolean; outside: boolean } | null => {
    const el = document.elementFromPoint(x, y);
    const tabEl = el?.closest<HTMLElement>("[data-tab]");
    if (tabEl) {
      const id = Number(tabEl.dataset.tab);
      const r = tabEl.getBoundingClientRect();
      const tab = useStore.getState().tabs.find((t) => t.id === id);
      const hit = dropTargetAt(x, draggedId, [{ id, left: r.left, width: r.width, groupId: tab?.groupId }], outside);
      if (!hit) return null;
      return { id: hit.id, after: hit.edge === "after", outside: tab?.groupId !== undefined ? !hit.joinGroup : outside };
    }
    const groupEl = el?.closest<HTMLElement>("[data-group]");
    if (groupEl) {
      const first = useStore.getState().tabs.find((x) => x.groupId === groupEl.dataset.group);
      const r = groupEl.getBoundingClientRect();
      return first ? { id: first.id, after: false, outside: outside || x < r.left + r.width / 2 } : null;
    }
    return null;
  };

  const startRename = (id: number) => {
    renameId.current = id;
    setRenaming(id);
  };
  const finishRename = (id: number, name: string | null) => {
    if (renameId.current !== id) return;
    renameId.current = null;
    setRenaming(null);
    if (name !== null) renameTab(id, name);
  };

  const startDrag = (e: ReactPointerEvent<HTMLElement>, id: number) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest(".x,.tab-rename")) return;
    dragCleanup.current?.();
    const from = { x: e.clientX, y: e.clientY };
    let moving = false;
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      dragCleanup.current = null;
      setMark(null);
    };
    const move = (ev: PointerEvent) => {
      if (!moving && Math.hypot(ev.clientX - from.x, ev.clientY - from.y) < 5) return;
      moving = true;
      const target = targetAt(ev.clientX, ev.clientY, id, ev.altKey);
      setMark(target && target.id !== id ? target : null);
    };
    const cancel = () => {
      stop();
    };
    const up = (ev: PointerEvent) => {
      stop();
      if (!moving) return;
      suppressClick.current = true;
      setTimeout(() => (suppressClick.current = false), 0);
      const target = targetAt(ev.clientX, ev.clientY, id, ev.altKey);
      const bar = navRef.current?.getBoundingClientRect();
      if (target) {
        if (target.id !== id) drop(id, target.id, target.after, target.outside);
      } else if (!bar || ev.clientX < bar.left || ev.clientX > bar.right || ev.clientY < bar.top || ev.clientY > bar.bottom) void detachTab(id);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    dragCleanup.current = stop;
  };

  const choose = (action: () => void) => {
    action();
    dismiss(true);
  };

  return (
    <nav
      className="tabs"
      ref={navRef}
      aria-label={t("tab.list")}
      onContextMenu={(e) => {
        if ((e.target as HTMLElement).closest("[data-tab],[data-group]")) return;
        e.preventDefault();
        openAreaMenu(e);
      }}
    >
      {tabs.map((tab, i) => {
        const group = groups.find((g) => g.id === tab.groupId);
        const startsGroup = group && tabs[i - 1]?.groupId !== group.id;
        const shown = !group?.collapsed || tab.id === active;
        return (
          <span key={tab.id} className="tab-slot">
            {startsGroup && (
              <span
                className="group-label"
                style={{ background: group.color, color: labelInk(group.color) }}
                data-group={group.id}
                role="button"
                tabIndex={0}
                aria-haspopup="menu"
                onClick={() => !suppressClick.current && toggle(group.id)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  openMenu(e.currentTarget, tab.id, group.id);
                }}
                onKeyDown={(e) => {
                  if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
                    e.preventDefault();
                    openMenu(e.currentTarget, tab.id, group.id);
                  }
                }}
                onDoubleClick={() => useStore.setState({ groupEdit: { mode: "rename", tab: tab.id } })}
              >
                {group.name}
              </span>
            )}
            {shown && (
              <span
                className={[tab.id === active ? "tab active" : "tab", mark?.id === tab.id ? `drop-${mark.after ? "after" : "before"}${mark.outside ? " drop-out" : ""}` : ""].join(" ").trim()}
                style={group ? { borderBottomColor: group.color } : undefined}
                data-tab={tab.id}
                onPointerDown={(e) => startDrag(e, tab.id)}
                onClick={() => !suppressClick.current && activate(tab.id)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  openMenu(e.currentTarget, tab.id);
                }}
                onKeyDown={(e) => {
                  if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
                    e.preventDefault();
                    openMenu(e.currentTarget, tab.id);
                  } else if (e.key === "F2" && renaming === null) {
                    e.preventDefault();
                    startRename(tab.id);
                  }
                }}
              >
                {renaming === tab.id ? (
                  <input
                    className="tab-rename"
                    aria-label={t("tab.name")}
                    defaultValue={tabLabel(tab)}
                    autoFocus
                    onFocus={(e) => e.currentTarget.select()}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === "Escape") {
                        e.preventDefault();
                        e.stopPropagation();
                        refocus.current = tab.id;
                        finishRename(tab.id, e.key === "Enter" ? e.currentTarget.value : null);
                      }
                    }}
                    onBlur={(e) => finishRename(tab.id, e.currentTarget.value)}
                  />
                ) : (
                  <button
                    type="button"
                    className="tab-select"
                    aria-current={tab.id === active ? "true" : undefined}
                    onClick={(e) => {
                      e.stopPropagation();
                      if (!suppressClick.current) activate(tab.id);
                    }}
                    onDoubleClick={() => startRename(tab.id)}
                  >
                    <span className="title">{tab.pinned ? "📌" : `${dirty[tab.id] ? "● " : ""}${reloaded[tab.id] ? "⟳ " : ""}${tabLabel(tab)}`}</span>
                  </button>
                )}
                {!tab.pinned && (
                  <Tip label={t("tab.close")}>
                    <button
                      className="x"
                      aria-label={t("tab.close")}
                      onClick={(e) => {
                        e.stopPropagation();
                        closeDoc(tab.id);
                      }}
                    >
                      <Icon name="close" size={12} />
                    </button>
                  </Tip>
                )}
              </span>
            )}
          </span>
        );
      })}
      <TabContextMenus
        menu={menu}
        menuRef={menuRef}
        menuTab={menuTab}
        menuGroup={menuGroup}
        sub={sub}
        setSub={setSub}
        detachedWindow={detachedWindow}
        t={t}
        choose={choose}
        dismiss={dismiss}
        startRename={startRename}
        pin={pin}
        groupTab={groupTab}
        ungroupTab={ungroupTab}
        ungroupAll={ungroupAll}
        toggle={toggle}
        sortTabs={sortTabs}
      />
    </nav>
  );
}
