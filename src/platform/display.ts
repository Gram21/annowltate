import { getCurrentWindow } from "@tauri-apps/api/window";

type WakeLockSentinel = { release: () => Promise<void> };
type WakeLocks = { request: (type: "screen") => Promise<WakeLockSentinel> };

let wanted = false;
let lock: WakeLockSentinel | null = null;
let listening = false;

const wakeLocks = () => (navigator as Navigator & { wakeLock?: WakeLocks }).wakeLock;

async function acquire() {
  const locks = wakeLocks();
  if (!wanted || !locks || lock) return;
  lock = await locks.request("screen").catch(() => null);
}

export const isFullscreen = () => getCurrentWindow().isFullscreen();
export const setFullscreen = (on: boolean) => getCurrentWindow().setFullscreen(on);

// REQ-VIW-219: the WebView wake lock. WebKit may not support it on every macOS version.
export async function keepDisplayAwake(on: boolean) {
  wanted = on;
  if (on) {
    if (!listening) {
      document.addEventListener("visibilitychange", () => {
        if (document.visibilityState === "visible") void acquire();
      });
      listening = true;
    }
    await acquire();
    return;
  }
  const held = lock;
  lock = null;
  await held?.release().catch(() => undefined);
}
