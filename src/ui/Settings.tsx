import { useEffect, useState } from "react";
import { translate, type Key } from "../model/i18n";
import { activeProfile, allProfiles, copyProfile, deleteProfile, exportProfile, importProfile, isBuiltin, setActive } from "../model/profiles";
import { editorPresets, parseEditor, presetOf, type EditorPreset } from "../model/synctex";
import { commitSettings, loadEditorCommand, run, saveEditorCommand, useStore } from "../state/store";
import { useDialog } from "./useDialog";

export function Settings() {
  const open = useStore((s) => s.settingsOpen);
  const settings = useStore((s) => s.settings);
  const locale = useStore((s) => s.locale);
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [editorText, setEditorText] = useState("");
  const [preset, setPreset] = useState<EditorPreset>("custom");
  useEffect(() => {
    if (!open) return;
    void loadEditorCommand()
      .then((argv) => {
        setEditorText(argv.join("\n"));
        setPreset(presetOf(argv));
      })
      .catch(() => undefined);
  }, [open]);
  const close = () => {
    setError(null);
    useStore.setState({ settingsOpen: false });
  };
  const root = useDialog(open, close);
  if (!open) return null;
  const t = (k: Key) => translate(locale, k);
  const active = activeProfile(settings);
  const attempt = (change: () => void) => {
    try {
      change();
      setError(null);
    } catch {
      setError(t("settings.invalid"));
    }
  };
  return (
    <div ref={root} className="metabox" role="dialog" aria-label={t("cmd.settings")}>
      <div>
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
        <label>
          {t("settings.export")}
          <textarea readOnly value={exportProfile(active)} />
        </label>
        <label>
          {t("settings.import")}
          <textarea value={text} onChange={(e) => setText(e.target.value)} />
        </label>
        <p>{t("settings.hint")}</p>
        <h3>{t("settings.synctex")}</h3>
        <label>
          {t("settings.synctexPreset")}
          <select value={preset} onChange={(e) => {
            const next = e.target.value as EditorPreset;
            setPreset(next);
            if (next !== "custom") setEditorText(editorPresets[next].join("\n"));
          }}>
            <option value="vscode">VS Code</option>
            <option value="texstudio">TeXstudio</option>
            <option value="vim">Vim</option>
            <option value="emacs">Emacs</option>
            <option value="custom">{t("settings.synctexCustom")}</option>
          </select>
        </label>
        <label>
          {t("settings.synctexCommand")}
          <textarea value={editorText} onChange={(e) => {
            setEditorText(e.target.value);
            setPreset(presetOf(parseEditor(e.target.value)));
          }} />
        </label>
        <div className="actions">
          <button type="button" onClick={() => void saveEditorCommand(parseEditor(editorText)).then(() => setError(null), () => setError(t("settings.synctexSaveFailed")))}>{t("settings.synctexSave")}</button>
        </div>
        {error && <p role="alert">{error}</p>}
        <div className="actions">
          <button type="button" disabled={!text} onClick={() => attempt(() => {
            commitSettings((s) => importProfile(s, text));
            setText("");
          })}>{t("settings.import")}</button>
          <button type="button" onClick={close}>{t("settings.close")}</button>
        </div>
      </div>
    </div>
  );
}
