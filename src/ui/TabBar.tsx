import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { labelInk } from "../model/contrast";
import { translate } from "../model/i18n";
import { tabLabel } from "../model/tabs";
import { closeDoc, closeGroup, detachTab, moveTabToMain, saveCloseGroup, useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";

export function TabBar() {
  const { dirty, reloaded, tabs, groups, active, locale, activate, pin, groupTab, ungroupTab, ungroupAll, toggle, drop, sortTabs, renameTab, detachedWindow } = useStore();
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);
  const visible = tabs.filter((x) => !groups.find((g) => g.id === x.groupId)?.collapsed || x.id === active);
  const [menu, setMenu] = useState<{ tabId: number; x: number; y: number; group?: string; bg?: boolean } | null>(null);
  const [sub, setSub] = useState(false);
  const [mark, setMark] = useState<{ id: number; after: boolean; outside: boolean } | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  const renameId = useRef<number | null>(null);
  const refocus = useRef<number | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const navRef = useRef<HTMLElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const menuTab = tabs.find((x) => x.id === menu?.tabId);

  useEffect(() => {
    if (renaming !== null || refocus.current === null) return;
    document.querySelector<HTMLElement>(`[data-tab="${refocus.current}"] .tab-select`)?.focus();
    refocus.current = null;
  }, [renaming]);
  useEffect(() => {
    if (menu) menuRef.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
  }, [menu]);
  useEffect(() => {
    if (!menu) return;
    const onPointerDown = (e: PointerEvent) => {
      if (!menuRef.current?.contains(e.target as Node)) setMenu(null);
    };
    window.addEventListener("pointerdown", onPointerDown);
    return () => window.removeEventListener("pointerdown", onPointerDown);
  }, [menu]);

  const menuGroup = groups.find((g) => g.id === menu?.group);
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
  const suppressClick = useRef(false);
  const targetAt = (x: number, y: number, outside: boolean): { id: number; after: boolean; outside: boolean } | null => {
    const el = document.elementFromPoint(x, y);
    const tabEl = el?.closest<HTMLElement>("[data-tab]");
    if (tabEl) {
      const r = tabEl.getBoundingClientRect();
      const after = x > r.left + r.width / 2;
      const rim = after ? x > r.left + r.width * 0.75 : x < r.left + r.width * 0.25;
      return { id: Number(tabEl.dataset.tab), after, outside: outside || rim };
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
    const from = { x: e.clientX, y: e.clientY };
    let moving = false;
    const move = (ev: PointerEvent) => {
      if (!moving && Math.hypot(ev.clientX - from.x, ev.clientY - from.y) < 5) return;
      moving = true;
      const target = targetAt(ev.clientX, ev.clientY, ev.altKey);
      setMark(target && target.id !== id ? target : null);
    };
    const up = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setMark(null);
      if (!moving) return;
      suppressClick.current = true;
      setTimeout(() => (suppressClick.current = false), 0);
      const target = targetAt(ev.clientX, ev.clientY, ev.altKey);
      const bar = navRef.current?.getBoundingClientRect();
      if (target) {
        if (target.id !== id) drop(id, target.id, target.after, target.outside);
      } else if (!bar || ev.clientX < bar.left || ev.clientX > bar.right || ev.clientY < bar.top || ev.clientY > bar.bottom) void detachTab(id);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  const groupEdit = (mode: "rename" | "color") => useStore.setState({ groupEdit: { mode, tab: menu!.tabId } });
  const dismiss = (restoreFocus: boolean) => {
    setMenu(null);
    if (restoreFocus) opener.current?.focus();
  };
  const choose = (action: () => void) => {
    action();
    dismiss(true);
  };
  const onMenuKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const items = [...e.currentTarget.querySelectorAll<HTMLElement>("[role=menuitem]")];
    const i = items.indexOf(document.activeElement as HTMLElement);
    const move = (n: number) => {
      e.preventDefault();
      items[(n + items.length) % items.length]?.focus();
    };
    if (e.key === "ArrowDown") move(i + 1);
    else if (e.key === "ArrowUp") move(i - 1);
    else if (e.key === "Home") move(0);
    else if (e.key === "End") move(items.length - 1);
    else if (e.key === "ArrowRight" && menu?.bg && i === items.findIndex((x) => x.hasAttribute("aria-haspopup"))) {
      e.preventDefault();
      setSub(true);
    } else if (e.key === "ArrowLeft" && sub) {
      e.preventDefault();
      setSub(false);
      items.find((x) => x.hasAttribute("aria-haspopup"))?.focus();
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      dismiss(true);
    }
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
        const shown = visible.includes(tab);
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
            {shown && <span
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
              <button type="button" className="tab-select" aria-current={tab.id === active ? "true" : undefined} onClick={(e) => { e.stopPropagation(); if (!suppressClick.current) activate(tab.id); }} onDoubleClick={() => startRename(tab.id)}>
                <span className="title">{tab.pinned ? "📌" : `${dirty[tab.id] ? "● " : ""}${reloaded[tab.id] ? "⟳ " : ""}${tabLabel(tab)}`}</span>
              </button>
              )}
              {!tab.pinned && (
                <Tip label={t("tab.close")}><button className="x" aria-label={t("tab.close")} onClick={(e) => { e.stopPropagation(); closeDoc(tab.id); }}><Icon name="close" size={12} /></button></Tip>
              )}
            </span>}
          </span>
        );
      })}
      {menu?.bg && (
        <div ref={menuRef} role="menu" aria-label={t("tab.areaMenu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
          <button type="button" role="menuitem" onClick={() => choose(() => useStore.setState({ groupEdit: { mode: "saved", tab: -1 } }))}>{t("cmd.groupOpenSaved")}</button>
          <div className="tab-submenu-host" onMouseEnter={() => setSub(true)} onMouseLeave={() => setSub(false)}>
            <button type="button" role="menuitem" aria-haspopup="menu" aria-expanded={sub} onClick={() => setSub(true)}>
              {t("tab.sort")} ▸
            </button>
            {sub && (
              <div role="menu" aria-label={t("tab.sort")} className="tab-menu tab-submenu">
                {(["name", "opened", "pages"] as const).flatMap((k) =>
                  ([false, true] as const).map((desc) => (
                    <button key={`${k}${desc}`} type="button" role="menuitem" onClick={() => choose(() => sortTabs(k, desc))}>
                      {t(`sort.${k}${desc ? "Desc" : "Asc"}` as Parameters<typeof translate>[1])}
                    </button>
                  )),
                )}
              </div>
            )}
          </div>
        </div>
      )}
      {menu && menuGroup && (
        <div ref={menuRef} role="menu" aria-label={t("group.menu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
          <button type="button" role="menuitem" onClick={() => choose(() => groupEdit("rename"))}>{t("group.rename")}</button>
          <button type="button" role="menuitem" onClick={() => choose(() => groupEdit("color"))}>{t("group.menuColor")}</button>
          <button type="button" role="menuitem" onClick={() => choose(() => toggle(menuGroup.id))}>{menuGroup.collapsed ? t("group.expand") : t("group.collapse")}</button>
          <button type="button" role="menuitem" onClick={() => choose(() => ungroupAll(menuGroup.id))}>{t("group.ungroupAll")}</button>
          <button type="button" role="menuitem" onClick={() => choose(() => void saveCloseGroup(menuGroup.id))}>{t("group.saveClose")}</button>
          <button type="button" role="menuitem" onClick={() => choose(() => void closeGroup(menuGroup.id))}>{t("tab.closeGroup")}</button>
        </div>
      )}
      {menu && !menu.group && menuTab && (
        <div ref={menuRef} role="menu" aria-label={t("tab.menu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
          <button type="button" role="menuitem" onClick={() => choose(() => pin(menuTab.id, !menuTab.pinned))}>
            {menuTab.pinned ? t("tab.unpin") : t("tab.pin")}
          </button>
          <button type="button" role="menuitem" onClick={() => { dismiss(false); startRename(menuTab.id); }}>{t("tab.rename")}</button>
          {menuTab.groupId ? (
            <>
              <button type="button" role="menuitem" onClick={() => choose(() => ungroupTab(menuTab.id))}>{t("tab.ungroup")}</button>
              <button type="button" role="menuitem" onClick={() => choose(() => void closeGroup(menuTab.groupId!))}>{t("tab.closeGroup")}</button>
            </>
          ) : (
            <button type="button" role="menuitem" onClick={() => choose(() => groupTab(menuTab.id))}>{t("tab.group")}</button>
          )}
          {detachedWindow && <button type="button" role="menuitem" onClick={() => choose(() => void moveTabToMain(menuTab.id))}>{t("tab.moveToMain")}</button>}
        </div>
      )}
    </nav>
  );
}
