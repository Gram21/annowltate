import { translate, type Key } from "../model/i18n";
import { COLORS, useStore } from "../state/store";
import { useDialog } from "./useDialog";
import { Tip } from "./Tooltip";

const titles = { rename: "cmd.groupRename", color: "cmd.groupSetColor", move: "cmd.tabMoveToGroup" } as const;

export function GroupDialog() {
  const { groupEdit, tabs, groups, locale, rename, recolor, setGroup } = useStore();
  const close = () => useStore.setState({ groupEdit: null });
  const root = useDialog(groupEdit !== null, close);
  if (!groupEdit) return null;
  const t = (k: Key) => translate(locale, k);
  const tab = tabs.find((x) => x.id === groupEdit.tab);
  const group = groups.find((g) => g.id === tab?.groupId);
  return (
    <div ref={root} className="metabox" role="dialog" aria-label={t(titles[groupEdit.mode])}>
      <div>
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
            <div className="actions">
              {COLORS.map((c) => (
                <Tip key={c} label={c}><button type="button" aria-label={c} aria-pressed={group.color === c} style={{ background: c }} onClick={() => (recolor(group.id, c), close())} /></Tip>
              ))}
            </div>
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
