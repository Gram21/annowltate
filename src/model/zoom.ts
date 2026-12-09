export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 8;
const STEP = 1.25;

export const clampZoom = (z: number) => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
// REQ-VIW-110
export const zoomIn = (z: number) => clampZoom(z * STEP);
// REQ-VIW-110
export const zoomOut = (z: number) => clampZoom(z / STEP);
export const scrollAfterZoom = (scroll: number, pointer: number, from: number, to: number) => ((scroll + pointer) * to) / from - pointer;
// REQ-VIW-120
export const fitWidth = (viewWidth: number, pageWidth: number) => clampZoom(viewWidth / pageWidth);
// REQ-VIW-120
export const fitPage = (viewWidth: number, viewHeight: number, pageWidth: number, pageHeight: number) => clampZoom(Math.min(viewWidth / pageWidth, viewHeight / pageHeight));
export const MAX_TILE_SCALE = 16;
// REQ-VIW-140
export const tileScale = (zoom: number, dpr: number) => Math.min(MAX_TILE_SCALE, Math.round(zoom * dpr * 100) / 100);
