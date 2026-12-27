import { useEffect, useState } from "react";
import { defaultMenu, ribbonTabs } from "../../model/commands";
import type { Key } from "../../model/i18n";
import { defaultRibbon, saveProfile, shortcutConflicts, shortcutOf, validateProfile, type Profile } from "../../model/profiles";
import { commitSettings } from "../../state/store";
import { commandIds, commandLabel, GroupEditor, toolbarIds, type T } from "./GroupEditor";

const hydrate = (profile: Profile): Profile => ({
  ...profile,
  ribbon: { ...defaultRibbon, ...profile.ribbon },
  menu: { ...defaultMenu, ...profile.menu },
});

export function ProfileEditor({ profile, t, mac, onError }: { profile: Profile; t: T; mac: boolean; onError: (message: string | null) => void }) {
  const [draft, setDraft] = useState<Profile>(() => hydrate(profile));
  useEffect(() => {
    setDraft(hydrate(profile));
  }, [profile]);
  const conflicts = shortcutConflicts(draft);
  const save = () => {
    try {
      commitSettings((s) => saveProfile(s, validateProfile(draft)));
      onError(null);
    } catch {
      onError(t("settings.invalid"));
    }
  };
  const setShortcut = (id: string, keys: string[]) => setDraft((d) => ({ ...d, shortcuts: { ...d.shortcuts, [id]: keys } }));
  return (
    <div>
      <h2>{t("settings.toolbar")}</h2>
      <GroupEditor
        multi
        t={t}
        groups={draft.toolbar}
        available={toolbarIds.filter((id) => !draft.toolbar.flat().includes(id))}
        onChange={(toolbar) => setDraft((d) => ({ ...d, toolbar }))}
      />
      <h2>{t("settings.ribbon")}</h2>
      {ribbonTabs.map((r) => {
        const groups = draft.ribbon?.[r.id] ?? [];
        return (
          <div key={r.id}>
            <h3>{t(r.label as Key)}</h3>
            <GroupEditor
              multi
              t={t}
              groups={groups}
              available={commandIds.filter((id) => !groups.flat().includes(id))}
              onChange={(next) => setDraft((d) => ({ ...d, ribbon: { ...d.ribbon, [r.id]: next } }))}
            />
          </div>
        );
      })}
      <h2>{t("settings.menu")}</h2>
      {Object.keys(defaultMenu).map((m) => {
        const items = draft.menu?.[m] ?? [];
        return (
          <div key={m}>
            <h3>{t(`menu.${m}` as Key)}</h3>
            <GroupEditor
              multi={false}
              t={t}
              groups={[items]}
              available={commandIds.filter((id) => !items.includes(id))}
              onChange={(next) => setDraft((d) => ({ ...d, menu: { ...d.menu, [m]: next[0] ?? [] } }))}
            />
          </div>
        );
      })}
      <h2>{t("settings.shortcuts")}</h2>
      {commandIds.map((id) => (
        <div key={id}>
          <label>
            {commandLabel(t, id)}
            <input
              readOnly
              value={(draft.shortcuts[id] ?? []).join(", ")}
              onKeyDown={(e) => {
                const key = shortcutOf(e, mac);
                if (!key) return;
                e.preventDefault();
                setShortcut(id, [key]);
              }}
            />
          </label>
          <button type="button" onClick={() => setShortcut(id, [])}>{t("settings.clear")}</button>
        </div>
      ))}
      {conflicts.map((c) => (
        <p role="alert" key={c.key}>{t("settings.conflict")} {c.key}: {c.ids.map((id) => commandLabel(t, id)).join(", ")}</p>
      ))}
      <div className="actions">
        <button type="button" disabled={conflicts.length > 0} onClick={save}>{t("settings.save")}</button>
      </div>
    </div>
  );
}
