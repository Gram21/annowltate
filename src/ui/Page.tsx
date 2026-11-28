import { useEffect, useRef } from "react";
import { loadTile } from "../state/store";

export function Page({ doc, rev, page, width, height }: { doc: number; rev: number; page: number; width: number; height: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const scale = 1.5;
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
  }, [doc, rev, page]);
  return <canvas ref={ref} style={{ width: width * scale, height: height * scale, maxWidth: "100%" }} />;
}
