import { invoke } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { z } from "zod";
import type { ReleaseNote } from "../model/releaseNotes";

export type AvailableUpdate = { version: string; currentVersion?: string; notes: string };

const ReleaseNoteSchema = z.object({
  version: z.string(),
  date: z.string().nullable(),
  body: z.string(),
});

let pending: Update | null = null;

export async function updateCheck(): Promise<AvailableUpdate | null> {
  pending = await check();
  if (!pending) return null;
  return {
    version: pending.version,
    ...(pending.currentVersion ? { currentVersion: pending.currentVersion } : {}),
    notes: pending.body ?? "",
  };
}

export async function updateReleaseNotes(from: string | undefined, to: string): Promise<ReleaseNote[]> {
  return z.array(ReleaseNoteSchema).parse(
    await invoke("update_release_notes", { from: from ?? null, to }),
  );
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
