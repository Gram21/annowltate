import { useEffect, useState } from "react";
import { languages, translate, type Key } from "../model/i18n";
import { activeProfile, allProfiles, clampSettle, copyProfile, deleteProfile, importProfile, isBuiltin, setActive, SETTLE_DEFAULT, SETTLE_MAX, SETTLE_MIN } from "../model/profiles";
import { isMac } from "../model/shortcuts";
import { editorPresets, parseEditor, presetOf, type EditorPreset } from "../model/synctex";
import {
  checkForUpdates,
  commitSettings,
  exportProfileFile,
  loadAuthor,
  loadEditorCommand,
  loadLanguage,
  loadSessionStart,
  loadSettle,
  run,
  saveAuthor,
  saveEditorCommand,
  saveLanguage,
  saveSessionStart,
  saveSettle,
  useStore,
  type SessionStart,
} from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { ProfileEditor } from "./settings/ProfileEditor";
import { useDialog } from "./useDialog";

const presetLabels: Record<keyof typeof editorPresets, string> = {
  vscode: "VS Code",
  texstudio: "TeXstudio",
  zed: "Zed",
  vim: "Vim",
  emacs: "Emacs",
};
const presetKeys = Object.keys(editorPresets) as (keyof typeof editorPresets)[];

export function Settings() {
  const open = useStore((s) => s.settingsOpen);
  const settings = useStore((s) => s.settings);
  const locale = useStore((s) => s.locale);
  const focus = useStore((s) => s.settingsFocus);
  const [error, setError] = useState<string | null>(null);
  const [editorText, setEditorText] = useState("");
  const [preset, setPreset] = useState<EditorPreset>("custom");
  const [sessionStart, setSessionStart] = useState<SessionStart>("restore");
  const [settle, setSettle] = useState(SETTLE_DEFAULT);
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

  useEffect(() => {
    if (open && focus === "synctex") document.getElementById("synctex-command")?.focus();
  }, [open, focus]);

  if (!open) return null;
  const t = (k: Key) => translate(locale, k);
  const active = activeProfile(settings);
  const mac = isMac();

  const attempt = (change: () => void) => {
    try {
      change();
      setError(null);
    } catch {
      setError(t("settings.invalid"));
    }
  };
  const runSetting = (task: Promise<unknown>, errorKey: Key | ((e: unknown) => Key), onSuccess?: () => void) => {
    void task.then(
      () => {
        onSuccess?.();
        setError(null);
      },
      (e: unknown) => setError(t(typeof errorKey === "function" ? errorKey(e) : errorKey)),
    );
  };
  const importFile = (file: File) => {
    runSetting(
      file.text().then((text) => commitSettings((s) => importProfile(s, text))),
      "settings.invalid",
    );
  };

  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={t("cmd.settings")}>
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
          <button type="button" onClick={() => runSetting(exportProfileFile(active), "settings.exportFailed")}>{t("settings.export")}</button>
          <label>
            {t("settings.import")}
            <input
              type="file"
              accept="application/json,.json"
              onChange={(e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (file) importFile(file);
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
              runSetting(saveSessionStart(next), "settings.restoreSaveFailed", () => setSessionStart(next));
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
            min={SETTLE_MIN}
            max={SETTLE_MAX}
            step={50}
            value={settle}
            onChange={(e) => setSettle(Number(e.target.value))}
            onBlur={() => {
              const next = clampSettle(settle);
              setSettle(next);
              runSetting(saveSettle(next), "settings.restoreSaveFailed");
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
              runSetting(saveLanguage(next), "settings.languageSaveFailed", () => setLanguage(next));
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
          <button type="button" onClick={() => runSetting(saveAuthor(author), "settings.authorSaveFailed")}>{t("settings.authorSave")}</button>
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
          <select
            value={preset}
            onChange={(e) => {
              const next = e.target.value as EditorPreset;
              setPreset(next);
              if (next !== "custom") setEditorText(editorPresets[next].join("\n"));
            }}
          >
            {presetKeys.map((k) => (
              <option key={k} value={k}>{presetLabels[k]}</option>
            ))}
            <option value="custom">{t("settings.synctexCustom")}</option>
          </select>
        </label>
        <label>
          {t("settings.synctexCommand")}
          <textarea
            id="synctex-command"
            value={editorText}
            onChange={(e) => {
              setEditorText(e.target.value);
              setPreset(presetOf(parseEditor(e.target.value)));
            }}
          />
        </label>
        <div className="actions">
          <button
            type="button"
            onClick={() =>
              runSetting(saveEditorCommand(parseEditor(editorText)), (e) =>
                (e as { code?: string } | null)?.code === "synctex.editor_declined" ? "synctex.editor_declined" : "settings.synctexSaveFailed",
              )
            }
          >
            {t("settings.synctexSave")}
          </button>
        </div>
        {error && <p role="alert">{error}</p>}
        {isBuiltin(active.name) ? (
          <p>{t("settings.readOnly")}</p>
        ) : (
          <ProfileEditor key={active.name} profile={active} t={t} mac={mac} onError={setError} />
        )}
        <div className="actions">
          <button type="button" onClick={close}>{t("settings.close")}</button>
        </div>
      </div>
    </div>
  );
}
