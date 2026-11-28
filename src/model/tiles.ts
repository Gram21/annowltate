export const TILE_SIZE = 512;

export type Tile = { x: number; y: number };

export function tileGrid(pageWidth: number, pageHeight: number, scale: number): Tile[] {
  const cols = Math.ceil(Math.max(1, Math.round(pageWidth * scale)) / TILE_SIZE);
  const rows = Math.ceil(Math.max(1, Math.round(pageHeight * scale)) / TILE_SIZE);
  return Array.from({ length: cols * rows }, (_, i) => ({ x: i % cols, y: Math.floor(i / cols) }));
}
