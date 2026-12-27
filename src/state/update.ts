import { updateCheck, updateInstall, updateRelaunch } from "../platform/updater";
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
    setUpdate(found ? { phase: "available", version: found.version, notes: found.notes, progress: null } : { phase: manual ? "upToDate" : "idle" });
  } catch {
    setUpdate({ phase: manual ? "error" : "idle" });
  }
}

export async function installUpdate() {
  setUpdate({ phase: "downloading", progress: null });
  try {
    await updateInstall((progress) => setUpdate({ progress }));
    await updateRelaunch();
  } catch {
    setUpdate({ phase: "error", progress: null });
  }
}

export const dismissUpdate = () => setUpdate({ phase: "idle", progress: null });
