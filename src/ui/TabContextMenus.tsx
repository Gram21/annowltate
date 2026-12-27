import type { KeyboardEvent, RefObject } from "react";
import type { Key } from "../model/i18n";
import type { SortKey, Tab, TabGroup } from "../model/tabs";
import { closeGroup, moveTabToMain, saveCloseGroup, useStore } from "../state/store";
import { handleMenuArrows } from "./useDismiss";

export type TabMenuState = { tabId: number; x: number; y: number; group?: string; bg?: boolean };

type Props = {
  menu: TabMenuState | null;
  menuRef: RefObject<HTMLDivElement | null>;
  menuTab: Tab | undefined;
  menuGroup: TabGroup | undefined;
  sub: boolean;
  setSub: (v: boolean) => void;
  detachedWindow: boolean;
  t: (k: Key) => string;
  choose: (action: () => void) => void;
  dismiss: (restoreFocus: boolean) => void;
  startRename: (id: number) => void;
  pin: (id: number, pinned: boolean) => void;
  groupTab: (id: number) => void;
  ungroupTab: (id: number) => void;
  ungroupAll: (groupId: string) => void;
  toggle: (groupId: string) => void;
  sortTabs: (key: SortKey, desc: boolean) => void;
};

export function TabContextMenus({
  menu,
  menuRef,
  menuTab,
  menuGroup,
  sub,
  setSub,
  detachedWindow,
  t,
  choose,
  dismiss,
  startRename,
  pin,
  groupTab,
  ungroupTab,
  ungroupAll,
  toggle,
  sortTabs,
}: Props) {
  if (!menu) return null;

  const groupEdit = (mode: "rename" | "color") => useStore.setState({ groupEdit: { mode, tab: menu.tabId } });

  const onMenuKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (handleMenuArrows(e, "[role=menuitem]")) return;
    const items = [...e.currentTarget.querySelectorAll<HTMLElement>("[role=menuitem]")];
    const i = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === "ArrowRight" && menu.bg && i === items.findIndex((x) => x.hasAttribute("aria-haspopup"))) {
      e.preventDefault();
      setSub(true);
    } else if (e.key === "ArrowLeft" && sub) {
      e.preventDefault();
      setSub(false);
      items.find((x) => x.hasAttribute("aria-haspopup"))?.focus();
    }
  };

  if (menu.bg) {
    return (
      <div ref={menuRef} role="menu" aria-label={t("tab.areaMenu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
        <button type="button" role="menuitem" onClick={() => choose(() => useStore.setState({ groupEdit: { mode: "saved", tab: -1 } }))}>
          {t("cmd.groupOpenSaved")}
        </button>
        <div className="tab-submenu-host" onMouseEnter={() => setSub(true)} onMouseLeave={() => setSub(false)}>
          <button type="button" role="menuitem" aria-haspopup="menu" aria-expanded={sub} onClick={() => setSub(true)}>
            {t("tab.sort")} ▸
          </button>
          {sub && (
            <div role="menu" aria-label={t("tab.sort")} className="tab-menu tab-submenu">
              {(["name", "opened", "pages"] as const).flatMap((k) =>
                ([false, true] as const).map((desc) => (
                  <button key={`${k}${desc}`} type="button" role="menuitem" onClick={() => choose(() => sortTabs(k, desc))}>
                    {t(`sort.${k}${desc ? "Desc" : "Asc"}` as Key)}
                  </button>
                )),
              )}
            </div>
          )}
        </div>
      </div>
    );
  }

  if (menuGroup) {
    return (
      <div ref={menuRef} role="menu" aria-label={t("group.menu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
        <button type="button" role="menuitem" onClick={() => choose(() => groupEdit("rename"))}>{t("group.rename")}</button>
        <button type="button" role="menuitem" onClick={() => choose(() => groupEdit("color"))}>{t("group.menuColor")}</button>
        <button type="button" role="menuitem" onClick={() => choose(() => toggle(menuGroup.id))}>{menuGroup.collapsed ? t("group.expand") : t("group.collapse")}</button>
        <button type="button" role="menuitem" onClick={() => choose(() => ungroupAll(menuGroup.id))}>{t("group.ungroupAll")}</button>
        <button type="button" role="menuitem" onClick={() => choose(() => void saveCloseGroup(menuGroup.id))}>{t("group.saveClose")}</button>
        <button type="button" role="menuitem" onClick={() => choose(() => void closeGroup(menuGroup.id))}>{t("tab.closeGroup")}</button>
      </div>
    );
  }

  if (!menu.group && menuTab) {
    return (
      <div ref={menuRef} role="menu" aria-label={t("tab.menu")} className="tab-menu" style={{ left: menu.x, top: menu.y }} onKeyDown={onMenuKey}>
        <button type="button" role="menuitem" onClick={() => choose(() => pin(menuTab.id, !menuTab.pinned))}>
          {menuTab.pinned ? t("tab.unpin") : t("tab.pin")}
        </button>
        <button type="button" role="menuitem" onClick={() => { dismiss(false); startRename(menuTab.id); }}>
          {t("tab.rename")}
        </button>
        {menuTab.groupId ? (
          <>
            <button type="button" role="menuitem" onClick={() => choose(() => ungroupTab(menuTab.id))}>{t("tab.ungroup")}</button>
            <button type="button" role="menuitem" onClick={() => choose(() => void closeGroup(menuTab.groupId!))}>{t("tab.closeGroup")}</button>
          </>
        ) : (
          <button type="button" role="menuitem" onClick={() => choose(() => groupTab(menuTab.id))}>{t("tab.group")}</button>
        )}
        {detachedWindow && (
          <button type="button" role="menuitem" onClick={() => choose(() => void moveTabToMain(menuTab.id))}>{t("tab.moveToMain")}</button>
        )}
      </div>
    );
  }

  return null;
}
