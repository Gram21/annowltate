import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";

export type AvailableUpdate = { version: string; notes: string };

let pending: Update | null = null;

export async function updateCheck(): Promise<AvailableUpdate | null> {
  pending = await check();
  return pending && { version: pending.version, notes: pending.body ?? "" };
}

export async function updateInstall(onProgress: (fraction: number | null) => void): Promise<void> {
  const target = pending;
  if (!target) throw new Error("no pending update");
  let total: number | undefined;
  let done = 0;
  await target.downloadAndInstall((event) => {
    if (event.event === "Started") total = event.data.contentLength;
    if (event.event === "Progress") {
      done += event.data.chunkLength;
      onProgress(total ? Math.min(1, done / total) : null);
    }
  });
}

export const updateRelaunch = () => relaunch();
