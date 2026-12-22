export const TILE_SIZE = 512;

export type Tile = { x: number; y: number; w: number; h: number };

export function tileGrid(pageWidth: number, pageHeight: number, scale: number): Tile[] {
  const fullW = Math.max(1, Math.round(pageWidth * scale));
  const fullH = Math.max(1, Math.round(pageHeight * scale));
  const cols = Math.ceil(fullW / TILE_SIZE);
  const rows = Math.ceil(fullH / TILE_SIZE);
  return Array.from({ length: cols * rows }, (_, i) => {
    const x = i % cols;
    const y = Math.floor(i / cols);
    return { x, y, w: Math.min(TILE_SIZE, fullW - x * TILE_SIZE), h: Math.min(TILE_SIZE, fullH - y * TILE_SIZE) };
  });
}
