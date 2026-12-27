import { commands, separator } from "../../model/commands";
import type { Key } from "../../model/i18n";
import { addIn, moveIn, removeIn, type Groups } from "../../model/profiles";
import { Tip } from "../Tooltip";

export type T = (k: Key) => string;

export const commandIds = Object.keys(commands);
export const toolbarIds = [...commandIds, "@page", "@zoom"];
export const commandLabel = (t: T, id: string) =>
  id === separator ? "────" : id.startsWith("@") ? t(id === "@page" ? "settings.widgetPage" : "settings.widgetZoom") : t(commands[id]!.label);

export function GroupEditor({ groups, onChange, available, t, multi }: { groups: Groups; onChange: (g: Groups) => void; available: string[]; t: T; multi: boolean }) {
  return (
    <div>
      {groups.map((row, g) => (
        <div key={g} className="group">
          {row.map((id, i) => (
            <span key={`${id}-${i}`}>
              {commandLabel(t, id)}
              <Tip label={t("settings.moveUp")}>
                <button type="button" aria-label={`${t("settings.moveUp")}: ${commandLabel(t, id)}`} disabled={i === 0} onClick={() => onChange(moveIn(groups, g, i, -1))}>↑</button>
              </Tip>
              <Tip label={t("settings.moveDown")}>
                <button type="button" aria-label={`${t("settings.moveDown")}: ${commandLabel(t, id)}`} disabled={i === row.length - 1} onClick={() => onChange(moveIn(groups, g, i, 1))}>↓</button>
              </Tip>
              <Tip label={t("settings.hide")}>
                <button type="button" aria-label={`${t("settings.hide")}: ${commandLabel(t, id)}`} onClick={() => onChange(removeIn(groups, g, i))}>×</button>
              </Tip>
            </span>
          ))}
          <select aria-label={t("settings.add")} value="" onChange={(e) => e.target.value && onChange(addIn(groups, g, e.target.value))}>
            <option value="">{t("settings.add")}</option>
            {available.map((id) => (
              <option key={id} value={id}>{commandLabel(t, id)}</option>
            ))}
          </select>
        </div>
      ))}
      {multi && <button type="button" onClick={() => onChange([...groups, []])}>{t("settings.addGroup")}</button>}
    </div>
  );
}
