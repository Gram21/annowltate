/**
 * Paints a rendered tile (or a sub-rectangle of a whole-page bitmap) `img` onto `canvas`.
 * When `left`/`top` are omitted (default), resizes the canvas to the painted size and paints at `(0, 0)`,
 * optionally setting CSS dimensions using `css` (CSS px per device px).
 * When `left` or `top` is given, composites onto the existing canvas without resizing it.
 */
export function paintTile(
  canvas: HTMLCanvasElement,
  img: ImageData,
  opts?: { left?: number; top?: number; css?: number; resize?: boolean; sx?: number; sy?: number; sw?: number; sh?: number },
): void {
  const hasCrop = opts?.sx !== undefined && opts?.sy !== undefined && opts?.sw !== undefined && opts?.sh !== undefined;
  const w = hasCrop ? opts.sw! : img.width;
  const h = hasCrop ? opts.sh! : img.height;
  const resize = opts?.resize ?? (opts?.left === undefined && opts?.top === undefined);
  if (resize) {
    if (canvas.width !== w) canvas.width = w;
    if (canvas.height !== h) canvas.height = h;
  }
  if (opts?.css !== undefined) {
    const cw = `${w * opts.css}px`;
    const ch = `${h * opts.css}px`;
    if (canvas.style.width !== cw) canvas.style.width = cw;
    if (canvas.style.height !== ch) canvas.style.height = ch;
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  if (hasCrop) {
    ctx.putImageData(img, -opts.sx!, -opts.sy!, opts.sx!, opts.sy!, w, h);
  } else {
    ctx.putImageData(img, opts?.left ?? 0, opts?.top ?? 0);
  }
}
