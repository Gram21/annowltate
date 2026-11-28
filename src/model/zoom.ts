export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 8;
const STEP = 1.25;

export const clampZoom = (z: number) => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
export const zoomIn = (z: number) => clampZoom(z * STEP);
export const zoomOut = (z: number) => clampZoom(z / STEP);
export const fitWidth = (viewWidth: number, pageWidth: number) => clampZoom(viewWidth / pageWidth);
// ponytail: whole-page bitmaps until 512 px tiling lands, so the scale is capped to bound memory
export const MAX_TILE_SCALE = 4;
export const tileScale = (zoom: number, dpr: number) => Math.min(MAX_TILE_SCALE, Math.round(zoom * dpr * 100) / 100);
