/**
 * Paints a rendered tile `img` onto `canvas`.
 * When `left`/`top` are omitted (default), resizes the canvas to the tile and paints at `(0, 0)`,
 * optionally setting CSS dimensions using `css` (CSS px per device px).
 * When `left` or `top` is given, composites onto the existing canvas without resizing it.
 */
export function paintTile(
  canvas: HTMLCanvasElement,
  img: ImageData,
  opts?: { left?: number; top?: number; css?: number; resize?: boolean },
): void {
  const resize = opts?.resize ?? (opts?.left === undefined && opts?.top === undefined);
  if (resize) {
    canvas.width = img.width;
    canvas.height = img.height;
  }
  if (opts?.css !== undefined) {
    canvas.style.width = `${img.width * opts.css}px`;
    canvas.style.height = `${img.height * opts.css}px`;
  }
  canvas.getContext("2d")?.putImageData(img, opts?.left ?? 0, opts?.top ?? 0);
}
