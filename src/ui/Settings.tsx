import { useEffect, useState } from "react";
import { languages, translate, type Key } from "../model/i18n";
import { commands, defaultMenu, ribbonTabs, separator } from "../model/commands";
import { activeProfile, addIn, allProfiles, copyProfile, defaultRibbon, deleteProfile, importProfile, isBuiltin, moveIn, removeIn, saveProfile, setActive, shortcutConflicts, shortcutOf, validateProfile, type Groups, type Profile } from "../model/profiles";
import { editorPresets, parseEditor, presetOf, type EditorPreset } from "../model/synctex";
import { checkForUpdates, commitSettings, exportProfileFile, loadAuthor, loadEditorCommand, loadLanguage, loadSessionStart, loadSettle, run, saveAuthor, saveLanguage, saveEditorCommand, saveSessionStart, saveSettle, useStore, type SessionStart } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";
import { Tip } from "./Tooltip";

type T = (k: Key) => string;

const commandIds = Object.keys(commands);
const toolbarIds = [...commandIds, "@page", "@zoom"];
const label = (t: T, id: string) => (id === separator ? "────" : id.startsWith("@") ? t(id === "@page" ? "settings.widgetPage" : "settings.widgetZoom") : t(commands[id]!.label));

function GroupEditor({ groups, onChange, available, t, multi }: { groups: Groups; onChange: (g: Groups) => void; available: string[]; t: T; multi: boolean }) {
  return (
    <div>
      {groups.map((row, g) => (
        <div key={g} className="group">
          {row.map((id, i) => (
            <span key={`${id}-${i}`}>
              {label(t, id)}
              <Tip label={t("settings.moveUp")}><button type="button" aria-label={`${t("settings.moveUp")}: ${label(t, id)}`} disabled={i === 0} onClick={() => onChange(moveIn(groups, g, i, -1))}>↑</button></Tip>
              <Tip label={t("settings.moveDown")}><button type="button" aria-label={`${t("settings.moveDown")}: ${label(t, id)}`} disabled={i === row.length - 1} onClick={() => onChange(moveIn(groups, g, i, 1))}>↓</button></Tip>
              <Tip label={t("settings.hide")}><button type="button" aria-label={`${t("settings.hide")}: ${label(t, id)}`} onClick={() => onChange(removeIn(groups, g, i))}>×</button></Tip>
            </span>
          ))}
          <select aria-label={t("settings.add")} value="" onChange={(e) => e.target.value && onChange(addIn(groups, g, e.target.value))}>
            <option value="">{t("settings.add")}</option>
            {available.map((id) => (
              <option key={id} value={id}>{label(t, id)}</option>
            ))}
          </select>
        </div>
      ))}
      {multi && <button type="button" onClick={() => onChange([...groups, []])}>{t("settings.addGroup")}</button>}
    </div>
  );
}

function ProfileEditor({ profile, t, mac, onError }: { profile: Profile; t: T; mac: boolean; onError: (message: string | null) => void }) {
  const [draft, setDraft] = useState<Profile>(() => ({ ...profile, ribbon: { ...defaultRibbon, ...profile.ribbon }, menu: { ...defaultMenu, ...profile.menu } }));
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
            {label(t, id)}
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
        <p role="alert" key={c.key}>{t("settings.conflict")} {c.key}: {c.ids.map((id) => label(t, id)).join(", ")}</p>
      ))}
      <div className="actions">
        <button type="button" disabled={conflicts.length > 0} onClick={save}>{t("settings.save")}</button>
      </div>
    </div>
  );
}

export function Settings() {
  const open = useStore((s) => s.settingsOpen);
  const settings = useStore((s) => s.settings);
  const locale = useStore((s) => s.locale);
  const [error, setError] = useState<string | null>(null);
  const [editorText, setEditorText] = useState("");
  const [preset, setPreset] = useState<EditorPreset>("custom");
  const [sessionStart, setSessionStart] = useState<SessionStart>("restore");
  const [settle, setSettle] = useState(300);
  const [author, setAuthor] = useState("");
  const [language, setLanguage] = useState("");
  useEffect(() => {
    if (!open) return;
    void loadEditorCommand()
      .then((argv) => {
        setEditorText(argv.join("\n"));
        setPreset(presetOf(argv));
      })
      .catch(() => undefined);
    void loadSessionStart().then(setSessionStart, () => undefined);
    void loadSettle().then(setSettle, () => undefined);
    void loadAuthor().then(setAuthor, () => undefined);
    void loadLanguage().then(setLanguage, () => undefined);
  }, [open]);
  const close = () => {
    setError(null);
    useStore.setState({ settingsOpen: false, settingsFocus: null });
  };
  const root = useDialog(open, close);
  const focus = useStore((s) => s.settingsFocus);
  useEffect(() => {
    if (open && focus === "synctex") document.getElementById("synctex-command")?.focus();
  }, [open, focus]);
  if (!open) return null;
  const t = (k: Key) => translate(locale, k);
  const active = activeProfile(settings);
  const mac = /Mac/i.test(navigator.platform);
  const attempt = (change: () => void) => {
    try {
      change();
      setError(null);
    } catch {
      setError(t("settings.invalid"));
    }
  };
  const importFile = async (file: File) => {
    try {
      const text = await file.text();
      commitSettings((s) => importProfile(s, text));
      setError(null);
    } catch {
      setError(t("settings.invalid"));
    }
  };
  const exportFile = () => void exportProfileFile(active).then(() => setError(null), () => setError(t("settings.exportFailed")));
  return (
    <div ref={root} className="metabox" role="dialog" aria-label={t("cmd.settings")}>
      <div>
        <DialogHeader title={t("cmd.settings")} onClose={close} />
        <h2>{t("settings.sectionProfile")}</h2>
        <label>
          {t("settings.profile")}
          <select value={active.name} onChange={(e) => attempt(() => commitSettings((s) => setActive(s, e.target.value)))}>
            {allProfiles(settings).map((p) => (
              <option key={p.name} value={p.name}>{p.name}</option>
            ))}
          </select>
        </label>
        <div className="actions">
          <button type="button" onClick={() => attempt(() => commitSettings((s) => copyProfile(s, active.name, `${active.name} copy`)))}>{t("settings.copy")}</button>
          <button type="button" disabled={isBuiltin(active.name)} onClick={() => attempt(() => commitSettings((s) => deleteProfile(s, active.name)))}>{t("settings.delete")}</button>
          <button type="button" onClick={() => void run("settings.reset")}>{t("cmd.settingsReset")}</button>
        </div>
        <div className="actions">
          <button type="button" onClick={exportFile}>{t("settings.export")}</button>
          <label>
            {t("settings.import")}
            <input
              type="file"
              accept="application/json,.json"
              onChange={(e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (file) void importFile(file);
              }}
            />
          </label>
        </div>
        <p className="hint">{t("settings.hint")}</p>
        <h2>{t("settings.sectionGeneral")}</h2>
        <label>
          {t("settings.sessionStart")}
          <select
            value={sessionStart}
            onChange={(e) => {
              const next = e.target.value as SessionStart;
              void saveSessionStart(next).then(() => {
                setSessionStart(next);
                setError(null);
              }, () => setError(t("settings.restoreSaveFailed")));
            }}
          >
            <option value="restore">{t("settings.sessionStart.restore")}</option>
            <option value="ask">{t("settings.sessionStart.ask")}</option>
            <option value="empty">{t("settings.sessionStart.empty")}</option>
          </select>
        </label>
        <label>
          {t("settings.settle")}
          <input
            type="number"
            min={100}
            max={5000}
            step={50}
            value={settle}
            onChange={(e) => setSettle(Number(e.target.value))}
            onBlur={() => {
              const next = Math.min(5000, Math.max(100, Math.round(settle) || 300));
              setSettle(next);
              void saveSettle(next).then(() => setError(null), () => setError(t("settings.restoreSaveFailed")));
            }}
          />
        </label>
        <label className="toggle">
          {t("settings.coverPage")}
          <input type="checkbox" checked={settings.coverPage} onChange={(e) => commitSettings((s) => ({ ...s, coverPage: e.target.checked }))} />
        </label>
        <label className="toggle">
          {t("settings.minimap")}
          <input type="checkbox" checked={!!settings.minimap} onChange={(e) => commitSettings((s) => ({ ...s, minimap: e.target.checked }))} />
        </label>
        <label className="toggle">
          {t("settings.commentOnMark")}
          <input type="checkbox" checked={settings.commentOnMark !== false} onChange={(e) => commitSettings((s) => ({ ...s, commentOnMark: e.target.checked }))} />
        </label>
        <label>
          {t("settings.language")}
          <select
            value={language}
            onChange={(e) => {
              const next = e.target.value;
              void saveLanguage(next).then(() => {
                setLanguage(next);
                setError(null);
              }, () => setError(t("settings.languageSaveFailed")));
            }}
          >
            <option value="">{t("settings.languageSystem")}</option>
            {languages.map((l) => (
              <option key={l} value={l}>{t(`language.${l}` as Key)}</option>
            ))}
          </select>
        </label>
        <label>
          {t("settings.author")}
          <input value={author} onChange={(e) => setAuthor(e.target.value)} />
        </label>
        <p className="hint">{t("settings.authorHint")}</p>
        <div className="actions">
          <button type="button" onClick={() => void saveAuthor(author).then(() => setError(null), () => setError(t("settings.authorSaveFailed")))}>{t("settings.authorSave")}</button>
        </div>
        <h2>{t("settings.sectionUpdates")}</h2>
        <label className="toggle">
          {t("settings.updateCheck")}
          <input type="checkbox" checked={settings.update_check} onChange={(e) => commitSettings((s) => ({ ...s, update_check: e.target.checked }))} />
        </label>
        <p className="hint">{t("settings.updateCheckHint")}</p>
        <div className="actions">
          <button type="button" onClick={() => void checkForUpdates(true)}>{t("settings.checkUpdates")}</button>
        </div>
        <h2>{t("settings.synctex")}</h2>
        <label>
          {t("settings.synctexPreset")}
          <select value={preset} onChange={(e) => {
            const next = e.target.value as EditorPreset;
            setPreset(next);
            if (next !== "custom") setEditorText(editorPresets[next].join("\n"));
          }}>
            <option value="vscode">VS Code</option>
            <option value="texstudio">TeXstudio</option>
            <option value="zed">Zed</option>
            <option value="vim">Vim</option>
            <option value="emacs">Emacs</option>
            <option value="custom">{t("settings.synctexCustom")}</option>
          </select>
        </label>
        <label>
          {t("settings.synctexCommand")}
          <textarea id="synctex-command" value={editorText} onChange={(e) => {
            setEditorText(e.target.value);
            setPreset(presetOf(parseEditor(e.target.value)));
          }} />
        </label>
        <div className="actions">
          <button type="button" onClick={() => void saveEditorCommand(parseEditor(editorText)).then(() => setError(null), (e: unknown) => setError(t((e as { code?: string } | null)?.code === "synctex.editor_declined" ? "synctex.editor_declined" : "settings.synctexSaveFailed")))}>{t("settings.synctexSave")}</button>
        </div>
        {error && <p role="alert">{error}</p>}
        {isBuiltin(active.name) ? (
          <p>{t("settings.readOnly")}</p>
        ) : (
          <ProfileEditor key={JSON.stringify(active)} profile={active} t={t} mac={mac} onError={setError} />
        )}
        <div className="actions">
          <button type="button" onClick={close}>{t("settings.close")}</button>
        </div>
      </div>
    </div>
  );
}
