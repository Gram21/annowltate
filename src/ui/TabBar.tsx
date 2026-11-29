import { labelInk } from "../model/contrast";
import { translate } from "../model/i18n";
import { closeDoc, useStore } from "../state/store";
import { Icon } from "./icons";

export function TabBar() {
  const { dirty, tabs, groups, active, locale, activate, pin, groupTab, ungroupTab, toggle, rename, reorder, setGroup } = useStore();
  const t = (k: Parameters<typeof translate>[1]) => translate(locale, k);
  const visible = tabs.filter((x) => !groups.find((g) => g.id === x.groupId)?.collapsed || x.id === active);

  return (
    <nav className="tabs">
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
                onDoubleClick={() => {
                  const name = prompt(t("group.rename"), group.name);
                  if (name) rename(group.id, name);
                }}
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
              onClick={() => activate(tab.id)}
              onContextMenu={(e) => {
                e.preventDefault();
                if (e.shiftKey) pin(tab.id, !tab.pinned);
                else if (group) ungroupTab(tab.id);
                else groupTab(tab.id);
              }}
            >
              <button type="button" className="tab-select" aria-current={tab.id === active ? "true" : undefined} onClick={(e) => { e.stopPropagation(); activate(tab.id); }}>
                <span className="title">{tab.pinned ? "📌" : `${dirty[tab.id] ? "● " : ""}${tab.title}`}</span>
              </button>
              {!tab.pinned && (
                <button className="x" aria-label={t("tab.close")} onClick={(e) => { e.stopPropagation(); closeDoc(tab.id); }}><Icon name="close" size={12} /></button>
              )}
            </span>
          </span>
        );
      })}
    </nav>
  );
}
