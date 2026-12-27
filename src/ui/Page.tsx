import { memo } from "react";
import { clientToPage } from "../model/keyboard";
import { isMac } from "../model/shortcuts";
import { isInverseClick } from "../model/synctex";
import { tileGrid } from "../model/tiles";
import { tileScale } from "../model/zoom";
import { inverseSearch, setCursor, useStore } from "../state/store";
import { Drag } from "./page/Drag";
import { Fields } from "./page/Fields";
import { keyboardPlacement } from "./page/keyboardPlacement";
import { Links } from "./page/Links";
import { Notes } from "./page/Notes";
import { AnnotMark, KeyCursor, Marks, RedactMarks, SyncMark } from "./page/Overlays";
import { SignGhost } from "./page/SignGhost";
import { TextLayer } from "./page/TextLayer";
import { Backdrop, PageText, TileCanvas } from "./page/TileCanvas";

export { Drag, Fields, Links, Notes, RedactMarks };

type Props = { doc: number; rev: number; page: number; width: number; height: number; zoom?: number; active?: boolean };

export const Page = memo(function Page({ doc, rev, page, width, height, zoom: fixed, active = true }: Props) {
  const global = useStore((s) => s.zoom);
  const current = useStore((s) => s.current === page);
  const zoom = fixed ?? global;
  const scale = tileScale(zoom, window.devicePixelRatio);
  const css = zoom / scale;
  return (
    <div
      id={fixed === undefined ? `page-${page}` : undefined}
      data-page={page}
      className="page"
      tabIndex={fixed === undefined ? (current ? 0 : -1) : undefined}
      onKeyDown={fixed === undefined ? (e) => keyboardPlacement(e, doc, page, { width, height }) : undefined}
      style={{ position: "relative", width: width * zoom, height: height * zoom }}
      onClick={(e) => {
        if (fixed === undefined && isInverseClick(e, isMac())) {
          const [x, y] = clientToPage(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect(), zoom);
          inverseSearch(doc, page, x, y);
        }
      }}
      onPointerMove={(e) => {
        if (fixed === undefined) {
          const [x, y] = clientToPage(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect(), zoom);
          setCursor(doc, page, x, y);
        }
      }}
    >
      {active && fixed === undefined && <Backdrop {...{ doc, rev, page, width, height }} />}
      {active && tileGrid(width, height, scale).map(({ x, y, w, h }) => (
        <TileCanvas key={`${scale}-${x}-${y}`} {...{ doc, rev, page, scale, x, y, w, h, css }} />
      ))}
      {fixed === undefined && <PageText {...{ doc, rev, page }} />}
      {active && fixed === undefined && (
        <>
          <TextLayer {...{ doc, rev, page, zoom }} />
          <Links {...{ doc, rev, page, zoom }} />
          <Fields {...{ doc, rev, page, zoom }} />
          <Drag {...{ doc, page, zoom }} />
          <Notes {...{ doc, rev, page, zoom, width, height }} />
          <SignGhost {...{ doc, page, zoom }} />
          <Marks {...{ doc, page, zoom }} />
          <RedactMarks {...{ doc, page, zoom }} />
          <AnnotMark {...{ doc, page, zoom }} />
          <SyncMark {...{ doc, page, zoom }} />
          <KeyCursor {...{ doc, page, zoom }} />
        </>
      )}
    </div>
  );
});
