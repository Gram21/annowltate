import { describe, expect, it } from "vitest";
import { cropBounds, hexRgb, opaqueBounds, pngAspect, recolor, removeBackground, resizeKeepingAspect, signatureRect } from "./signature";

const px = (...v: number[][]) => new Uint8ClampedArray(v.flat());

describe("signature images (REQ-SIG-10)", () => {
  it("makes light pixels transparent and keeps dark ink", () => {
    const d = px([255, 255, 255, 255], [10, 10, 40, 255]);
    removeBackground(d, 200);
    expect([d[3], d[7]]).toEqual([0, 255]);
  });

  it("finds the ink bounds", () => {
    const w = 3, h = 2;
    const d = new Uint8ClampedArray(w * h * 4);
    d[(1 * w + 2) * 4 + 3] = 255;
    expect(opaqueBounds(d, w, h)).toEqual([2, 1, 1, 1]);
    expect(opaqueBounds(new Uint8ClampedArray(16), 2, 2)).toBeNull();
  });

  it("recolors ink and keeps alpha (REQ-SIG-50)", () => {
    const d = px([10, 20, 30, 77]);
    recolor(d, hexRgb("#0000ff"));
    expect([...d]).toEqual([0, 0, 255, 77]);
  });

  it("resizes with a lower bound (REQ-SIG-100)", () => {
    expect(resizeKeepingAspect(100, 20)).toBe(120);
    expect(resizeKeepingAspect(100, -90)).toBe(30);
  });

  it("centers the placement box on the cursor", () => {
    expect(signatureRect(100, 50, 100, 2)).toEqual([50, 25, 100, 50]);
    expect(signatureRect(0, 0, 100, 2)).toEqual([0, 0, 100, 50]);
  });

  it("REQ-SIG-20 clears at least 98 % of background and at most 5 % of ink in a noisy photo", () => {
    const w = 200, h = 100;
    const d = new Uint8ClampedArray(w * h * 4);
    const ink: boolean[] = [];
    for (let i = 0; i < w * h; i++) {
      const x = i % w, y = Math.floor(i / w);
      const isInk = y > 40 && y < 60 && x > 30 && x < 170;
      const noise = (i * 7919) % 41;
      const v = isInk ? 20 + noise : 215 + (noise % 30);
      d.set([v, v, v, 255], i * 4);
      ink.push(isInk);
    }
    removeBackground(d, 200);
    let bg = 0, bgClear = 0, inkTotal = 0, inkClear = 0;
    ink.forEach((isInk, i) => {
      const clear = d[i * 4 + 3] === 0;
      if (isInk) (inkTotal++, clear && inkClear++);
      else (bg++, clear && bgClear++);
    });
    expect(bgClear / bg).toBeGreaterThanOrEqual(0.98);
    expect(inkClear / inkTotal).toBeLessThanOrEqual(0.05);
  });

  it("REQ-SIG-30 a higher threshold keeps more pixels opaque", () => {
    const alpha = (threshold: number) => {
      const d = px([180, 180, 180, 255]);
      removeBackground(d, threshold);
      return d[3];
    };
    expect([150, 200, 250].map(alpha)).toEqual([0, 128, 255]);
  });

  it("REQ-SIG-40 crops to the ink bounds plus 2 % of the image width and stays inside the image", () => {
    const w = 100, h = 50;
    const d = new Uint8ClampedArray(w * h * 4);
    for (let y = 20; y < 30; y++) for (let x = 40; x < 60; x++) d[(y * w + x) * 4 + 3] = 255;
    expect(cropBounds(d, w, h)).toEqual([38, 18, 24, 14]);
    d[3] = 255;
    expect(cropBounds(d, w, h)).toEqual([0, 0, 62, 32]);
    expect(cropBounds(new Uint8ClampedArray(16), 2, 2)).toBeNull();
  });

  it("computes PNG aspect ratio safely from raw base64 or data URLs", () => {
    const header = new Uint8Array(24);
    const view = new DataView(header.buffer);
    view.setUint32(16, 200);
    view.setUint32(20, 100);
    const b64 = btoa(String.fromCharCode(...header));
    expect(pngAspect(b64)).toBe(2);
    expect(pngAspect(`data:image/png;base64,${b64}`)).toBe(2);
    expect(pngAspect("short")).toBe(1);
    view.setUint32(20, 0);
    expect(pngAspect(btoa(String.fromCharCode(...header)))).toBe(1);
  });
});
