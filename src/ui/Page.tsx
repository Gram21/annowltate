import { useEffect, useRef } from "react";
import { tileScale } from "../model/zoom";
import { loadTile, useStore } from "../state/store";

export function Page({ doc, rev, page, width, height }: { doc: number; rev: number; page: number; width: number; height: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const zoom = useStore((s) => s.zoom);
  const scale = tileScale(zoom, window.devicePixelRatio);
  useEffect(() => {
    let live = true;
    loadTile(doc, rev, page, scale).then((img) => {
      const c = ref.current;
      if (!live || !img || !c) return;
      c.width = img.width;
      c.height = img.height;
      c.getContext("2d")!.putImageData(img, 0, 0);
    });
    return () => {
      live = false;
    };
  }, [doc, rev, page, scale]);
  return <canvas ref={ref} style={{ width: width * zoom, height: height * zoom }} />;
}
