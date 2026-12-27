import { resolveLocale } from "../model/i18n";
import { exportProfile, type Profile, type Settings } from "../model/profiles";
import { authorSet, languageGet, languageSet, sessionStartSet, settingsExport, settleSet, synctexEditorSet, type SessionStart } from "../platform/ipc";
import { writeStorage } from "../platform/storage";
import { useStore } from "./state";

export function commitSettings(change: (s: Settings) => Settings) {
  const settings = change(useStore.getState().settings);
  writeStorage("settings", JSON.stringify(settings));
  useStore.setState({ settings });
}

export async function initLanguage() {
  const locale = resolveLocale(await languageGet(), navigator.language);
  useStore.setState({ locale });
}

export async function saveLanguage(language: string) {
  await languageSet(language);
  const locale = resolveLocale(language, navigator.language);
  useStore.setState({ locale });
}

export const saveAuthor = (author: string) => authorSet(author);
export const saveEditorCommand = (editor: string[]) => synctexEditorSet(editor, useStore.getState().locale);
export const saveSettle = (ms: number) => settleSet(ms);
export const saveSessionStart = (mode: SessionStart) => sessionStartSet(mode);
export const exportProfileFile = (p: Profile) => settingsExport(`${p.name}.json`, exportProfile(p));
