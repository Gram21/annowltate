import { describe, expect, it } from "vitest";
import { hexRgb, opaqueBounds, recolor, removeBackground, resizeKeepingAspect, signatureRect } from "./signature";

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
});
