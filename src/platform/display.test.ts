// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { keepDisplayAwake } from "./display";

vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({}) }));

it("REQ-VIW-219 requests a screen wake lock and releases it", async () => {
  const release = vi.fn(async () => undefined);
  const request = vi.fn(async () => ({ release }));
  Object.defineProperty(navigator, "wakeLock", { value: { request }, configurable: true });
  await keepDisplayAwake(true);
  expect(request).toHaveBeenCalledWith("screen");
  await keepDisplayAwake(false);
  expect(release).toHaveBeenCalled();
});
