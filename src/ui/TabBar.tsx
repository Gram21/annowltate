import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { labelInk } from "../model/contrast";
import { translate } from "../model/i18n";
import { closeDoc, closeGroup, detachTab, useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";

export function TabBar() {
  const { dirty, reloaded, tabs, groups, active, locale, activate, pin, groupTab, ungroupTab, toggle, reorder, setGroup } = useStore();
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);
  const visible = tabs.filter((x) => !groups.find((g) => g.id === x.groupId)?.collapsed || x.id === active);
  const [menu, setMenu] = useState<{ tabId: number; x: number; y: number } | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const navRef = useRef<HTMLElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const menuTab = tabs.find((x) => x.id === menu?.tabId);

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

  const openMenu = (el: HTMLElement, tabId: number) => {
    const r = el.getBoundingClientRect();
    opener.current = el.querySelector<HTMLElement>(".tab-select");
    setMenu({ tabId, x: r.left, y: r.bottom });
  };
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
    else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      dismiss(true);
    }
  };

  return (
    <nav className="tabs" ref={navRef} aria-label={t("tab.list")}>
      {visible.map((tab, i) => {
        const group = groups.find((g) => g.id === tab.groupId);
        const startsGroup = group && visible[i - 1]?.groupId !== group.id;
        return (
          <span key={tab.id} className="tab-slot">
            {startsGroup && (
              <span
                className="group-label"
                style={{ background: group.color, color: labelInk(group.color) }}
                onClick={() => toggle(group.id)}
                onDragOver={(e) => e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  setGroup(Number(e.dataTransfer.getData("text/plain")), group.id);
                }}
                onDoubleClick={() => useStore.setState({ groupEdit: { mode: "rename", tab: tab.id } })}
              >
                {group.name}
              </span>
            )}
            <span
              className={tab.id === active ? "tab active" : "tab"}
              style={group ? { borderBottomColor: group.color } : undefined}
              draggable
              onDragStart={(e) => {
                e.dataTransfer.setData("text/plain", String(tab.id));
                e.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => {
                e.preventDefault();
                const from = Number(e.dataTransfer.getData("text/plain"));
                if (from === tab.id) return;
                setGroup(from, tab.groupId);
                reorder(from, tabs.findIndex((x) => x.id === tab.id));
              }}
              onDragEnd={(e) => {
                const bar = navRef.current?.getBoundingClientRect();
                const outside = !bar || e.clientX < bar.left || e.clientX > bar.right || e.clientY < bar.top || e.clientY > bar.bottom;
                if (e.dataTransfer.dropEffect === "none" && outside) void detachTab(tab.id);
              }}
              onClick={() => activate(tab.id)}
              onContextMenu={(e) => {
                e.preventDefault();
                openMenu(e.currentTarget, tab.id);
              }}
              onKeyDown={(e) => {
                if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
                  e.preventDefault();
                  openMenu(e.currentTarget, tab.id);
                }
              }}
            >
              <button type="button" className="tab-select" aria-current={tab.id === active ? "true" : undefined} onClick={(e) => { e.stopPropagation(); activate(tab.id); }}>
                <span className="title">{tab.pinned ? "📌" : `${dirty[tab.id] ? "● " : ""}${reloaded[tab.id] ? "⟳ " : ""}${tab.title}`}</span>
              </button>
              {!tab.pinned && (
                <Tip label={t("tab.close")}><button className="x" aria-label={t("tab.close")} onClick={(e) => { e.stopPropagation(); closeDoc(tab.id); }}><Icon name="close" size={12} /></button></Tip>
              )}
            </span>
          </span>
        );
      })}
      {menu && menuTab && (
        <div ref={menuRef} role="menu" aria-label={t("tab.menu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
          <button type="button" role="menuitem" onClick={() => choose(() => pin(menuTab.id, !menuTab.pinned))}>
            {menuTab.pinned ? t("tab.unpin") : t("tab.pin")}
          </button>
          {menuTab.groupId ? (
            <>
              <button type="button" role="menuitem" onClick={() => choose(() => ungroupTab(menuTab.id))}>{t("tab.ungroup")}</button>
              <button type="button" role="menuitem" onClick={() => choose(() => void closeGroup(menuTab.groupId!))}>{t("tab.closeGroup")}</button>
            </>
          ) : (
            <button type="button" role="menuitem" onClick={() => choose(() => groupTab(menuTab.id))}>{t("tab.group")}</button>
          )}
        </div>
      )}
    </nav>
  );
}
