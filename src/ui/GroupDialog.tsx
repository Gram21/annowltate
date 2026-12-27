import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { HEX_COLOR_RE } from "../model/color";
import { labelInk } from "../model/contrast";
import { translate, type Key } from "../model/i18n";
import { COLORS, deleteSavedGroup, listSavedGroups, openSavedGroup, useStore, type SavedGroup } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";

const titles = { rename: "cmd.groupRename", color: "cmd.groupSetColor", move: "cmd.tabMoveToGroup", saved: "group.saved" } as const;

export function GroupDialog() {
  const { groupEdit, tabs, groups, locale, rename, recolor, setGroup } = useStore(
    useShallow((s) => ({
      groupEdit: s.groupEdit,
      tabs: s.tabs,
      groups: s.groups,
      locale: s.locale,
      rename: s.rename,
      recolor: s.recolor,
      setGroup: s.setGroup,
    })),
  );
  const close = () => useStore.setState({ groupEdit: null });
  const root = useDialog(groupEdit !== null, close);
  const [saved, setSaved] = useState<SavedGroup[]>([]);
  const savedMode = groupEdit?.mode === "saved";
  useEffect(() => {
    if (savedMode) void listSavedGroups().then(setSaved, () => setSaved([]));
  }, [savedMode]);
  if (!groupEdit) return null;
  const t = (k: Key) => translate(locale, k);
  const tab = tabs.find((x) => x.id === groupEdit.tab);
  const group = groups.find((g) => g.id === tab?.groupId);
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t(titles[groupEdit.mode])}>
      <div>
        <DialogHeader title={t(titles[groupEdit.mode])} onClose={close} />
        {groupEdit.mode === "rename" && group && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const name = String(new FormData(e.currentTarget).get("name") ?? "").trim();
              if (name === "") return;
              rename(group.id, name);
              close();
            }}
          >
            <label>
              {t("group.name")}
              <input name="name" defaultValue={group.name} required />
            </label>
            <div className="actions">
              <button type="submit">{t("group.save")}</button>
            </div>
          </form>
        )}
        {groupEdit.mode === "color" && group && (
          <div>
            <p>{t("group.color")}</p>
            <div className="swatches">
              {COLORS.map((c) => (
                <button key={c} type="button" aria-label={c} title={c} aria-pressed={group.color.toLowerCase() === c.toLowerCase()} style={{ background: c }} onClick={() => (recolor(group.id, c), close())}>
                  {group.color.toLowerCase() === c.toLowerCase() ? "✓" : ""}
                </button>
              ))}
            </div>
            <label className="color-custom">
              {t("group.colorCustom")}
              <input type="color" aria-label={t("group.colorCustom")} value={HEX_COLOR_RE.test(group.color) ? group.color : "#4285f4"} onChange={(e) => recolor(group.id, e.target.value)} />
            </label>
          </div>
        )}
        {groupEdit.mode === "saved" && (
          <div>
            {saved.length === 0 && <p>{t("group.savedNone")}</p>}
            {saved.map((g) => (
              <div key={g.id} className="actions">
                <span style={{ background: g.color, color: labelInk(g.color) }} className="group-label">{g.name} ({g.count})</span>
                <button type="button" onClick={() => (void openSavedGroup(g.id), close())}>{t("group.savedOpen")}</button>
                <button
                  type="button"
                  onClick={() =>
                    void deleteSavedGroup(g.id)
                      .then(() => setSaved((l) => l.filter((x) => x.id !== g.id)))
                      .catch(() => undefined)
                  }
                >
                  {t("group.savedDelete")}
                </button>
              </div>
            ))}
          </div>
        )}
        {groupEdit.mode === "move" && tab && (
          <div className="actions">
            {tab.groupId !== undefined && <button type="button" onClick={() => (setGroup(tab.id, undefined), close())}>{t("tab.ungroup")}</button>}
            {groups.filter((g) => g.id !== tab.groupId).map((g) => (
              <button key={g.id} type="button" onClick={() => (setGroup(tab.id, g.id), close())}>{g.name}</button>
            ))}
          </div>
        )}
        <div className="actions">
          <button type="button" onClick={close}>{t("settings.close")}</button>
        </div>
      </div>
    </div>
  );
}
