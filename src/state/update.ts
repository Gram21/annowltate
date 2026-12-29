import { isVersionSkipped, type ReleaseNote } from "../model/releaseNotes";
import { updateCheck, updateInstall, updateRelaunch, updateReleaseNotes } from "../platform/updater";
import { commitSettings } from "./settings";
import { useStore } from "./state";
import type { UpdateState } from "./types";

const setUpdate = (update: Partial<UpdateState>) => useStore.setState((s) => ({ update: { ...s.update, ...update } }));

// REQ-PLT-60
export async function checkForUpdates(manual: boolean) {
  const { settings, update } = useStore.getState();
  if (!manual && !settings.update_check) return;
  if (update.phase === "checking" || update.phase === "downloading") return;
  setUpdate({ phase: "checking" });
  try {
    const found = await updateCheck();
    if (!found) {
      useStore.setState({ updateDetailsOpen: false });
      setUpdate({ phase: manual ? "upToDate" : "idle", releaseNotes: [], notesStatus: "idle", progress: null });
      return;
    }
    if (!manual && isVersionSkipped(found.version, settings.skippedVersion)) {
      useStore.setState({ updateDetailsOpen: false });
      setUpdate({ phase: "idle", releaseNotes: [], notesStatus: "idle", progress: null });
      return;
    }
    useStore.setState({ updateDetailsOpen: false });
    setUpdate({
      phase: "available",
      version: found.version,
      currentVersion: found.currentVersion ?? "",
      notes: found.notes,
      releaseNotes: [],
      notesStatus: "idle",
      progress: null,
    });
  } catch {
    useStore.setState({ updateDetailsOpen: false });
    setUpdate({ phase: manual ? "error" : "idle", progress: null });
  }
}

export async function loadUpdateReleaseNotes(force = false) {
  const { update } = useStore.getState();
  if (update.phase !== "available" || !update.version) return;
  if (!force && (update.notesStatus === "loading" || update.notesStatus === "loaded")) return;
  const targetVersion = update.version;
  const fallbackBody = update.notes.trim();
  setUpdate({ notesStatus: "loading" });
  try {
    const entries = await updateReleaseNotes(update.currentVersion || undefined, targetVersion);
    if (useStore.getState().update.version !== targetVersion) return;
    if (entries.length > 0) {
      setUpdate({ releaseNotes: entries, notesStatus: "loaded" });
    } else if (fallbackBody) {
      const fallback: ReleaseNote[] = [{ version: targetVersion, date: null, body: fallbackBody }];
      setUpdate({ releaseNotes: fallback, notesStatus: "loaded" });
    } else {
      setUpdate({ releaseNotes: [], notesStatus: "loaded" });
    }
  } catch {
    if (useStore.getState().update.version !== targetVersion) return;
    if (fallbackBody) {
      const fallback: ReleaseNote[] = [{ version: targetVersion, date: null, body: fallbackBody }];
      setUpdate({ releaseNotes: fallback, notesStatus: "loaded" });
    } else {
      setUpdate({ releaseNotes: [], notesStatus: "error" });
    }
  }
}

export function openUpdateDetails() {
  if (useStore.getState().update.phase !== "available") return;
  useStore.setState({ updateDetailsOpen: true });
  void loadUpdateReleaseNotes();
}

export const closeUpdateDetails = () => useStore.setState({ updateDetailsOpen: false });

export async function installUpdate() {
  useStore.setState({ updateDetailsOpen: false });
  setUpdate({ phase: "downloading", progress: null });
  try {
    await updateInstall((progress) => setUpdate({ progress }));
    await updateRelaunch();
  } catch {
    setUpdate({ phase: "error", progress: null });
  }
}

export const dismissUpdate = () => {
  useStore.setState({ updateDetailsOpen: false });
  setUpdate({ phase: "idle", progress: null });
};

export const skipUpdate = () => {
  const version = useStore.getState().update.version;
  if (version) commitSettings((s) => ({ ...s, skippedVersion: version }));
  useStore.setState({ updateDetailsOpen: false });
  setUpdate({ phase: "idle", progress: null });
};
