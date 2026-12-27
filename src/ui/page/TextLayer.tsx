import { useEffect, useRef, useState } from "react";
import { format, translate, type Key } from "../../model/i18n";
import { clientToPage } from "../../model/keyboard";
import { isMarkup, type Tool } from "../../model/markup";
import { activeProfile } from "../../model/profiles";
import { isMac, shortcutLabels } from "../../model/shortcuts";
import { isCollapsed, pageRanges, type CharPos } from "../../model/textsel";
import {
  announceSelection,
  commentMarkAt,
  copySelection,
  hitText,
  loadTextRects,
  markSelection,
  run,
  saveMarkComment,
  selectPage,
  selectUnit,
  selectionWords,
  useStore,
} from "../../state/store";
import { Tip } from "../Tooltip";

type TextDrag = { anchor: CharPos | null; queue: Promise<void>; seq: number; multi: boolean; at: { x: number; y: number } };

const textTool = (t: Tool | null) => t === null || t === "select" || isMarkup(t);

export function TextLayer({ doc, rev, page, zoom }: { doc: number; rev: number; page: number; zoom: number }) {
  const tool = useStore((s) => s.tool);
  const locale = useStore((s) => s.locale);
  const settings = useStore((s) => s.settings);
  const sel = useStore((s) => s.textSel);
  const range = sel && sel.doc === doc ? pageRanges(sel).find((r) => r.page === page) : undefined;
  const start = range?.start ?? -1;
  const end = range?.end ?? -1;
  const [rects, setRects] = useState<[number, number, number, number][]>([]);
  const [busy, setBusy] = useState(false);
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const [words, setWords] = useState(0);
  const comment = useStore((s) => (s.markComment?.doc === doc && s.markComment.page === page ? s.markComment : null));
  const drag = useRef<TextDrag | null>(null);
  const active = textTool(tool);
  useEffect(() => {
    let live = true;
    if (start < 0) setRects([]);
    else void loadTextRects(doc, page, start, end).then((r) => live && setRects(r));
    return () => {
      live = false;
    };
  }, [doc, rev, page, start, end]);
  const at = (e: React.MouseEvent<HTMLElement>) => {
    const [x, y] = clientToPage(e.clientX, e.clientY, e.currentTarget.getBoundingClientRect(), zoom);
    return { x, y };
  };
  const setSel = (anchor: CharPos, focus: CharPos) => useStore.setState({ textSel: { doc, anchor, focus } });
  const begin = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!active || e.button !== 0 || (e.ctrlKey && isMac())) return;
    setMenuAt(null);
    e.currentTarget.setPointerCapture(e.pointerId);
    const p = at(e);
    const cur = useStore.getState().textSel;
    const base = cur?.doc === doc ? cur : null;
    const d: TextDrag = { anchor: e.shiftKey && base ? base.anchor : null, queue: Promise.resolve(), seq: 0, multi: e.detail > 1, at: p };
    drag.current = d;
    setBusy(true);
    const unit = e.detail > 2 ? "line" : e.detail === 2 ? "word" : null;
    d.queue = hitText(doc, page, p.x, p.y).then(async (pos) => {
      if (!pos) return useStore.setState({ textSel: null });
      if (e.shiftKey && base) return setSel(base.anchor, pos);
      const picked = unit ? await selectUnit(doc, pos, unit) : { doc, anchor: pos, focus: pos };
      if (!picked) return;
      d.anchor = picked.anchor;
      setSel(picked.anchor, picked.focus);
    });
  };
  const move = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>(".page[data-page]");
    const target = el?.dataset.page !== undefined ? Number(el.dataset.page) : page;
    const [x, y] = clientToPage(e.clientX, e.clientY, (el ?? e.currentTarget).getBoundingClientRect(), zoom);
    const seq = ++d.seq;
    d.queue = d.queue.then(async () => {
      if (d.seq !== seq || !d.anchor) return;
      const focus = await hitText(doc, target, x, y);
      if (focus && d.anchor) setSel(d.anchor, focus);
    });
  };
  const release = () => {
    const d = drag.current;
    drag.current = null;
    setBusy(false);
    if (!d) return;
    void d.queue.then(() => {
      const s = useStore.getState().textSel;
      if (!d.anchor || !s) return;
      if (isCollapsed(s) && !d.multi) {
        useStore.setState({ textSel: null });
        return isMarkup(useStore.getState().tool) ? commentMarkAt(doc, page, d.at.x, d.at.y) : undefined;
      }
      const kind = useStore.getState().tool;
      if (isMarkup(kind)) return markSelection(kind);
      announceSelection(s);
    });
  };
  const hasSel = sel?.doc === doc;
  const first = hasSel ? rects[0] : undefined;
  const last = rects[rects.length - 1];
  const menu = menuAt && !busy && active;
  const place = !hasSel
    ? { left: menuAt?.x ?? 0, top: menuAt?.y ?? 0 }
    : first
      ? first[1] * zoom < 40
        ? { left: first[0] * zoom, top: (last ? last[1] + last[3] : 0) * zoom + 4 }
        : { left: first[0] * zoom, top: first[1] * zoom - 4, transform: "translateY(-100%)" }
      : { left: menuAt?.x ?? 0, top: menuAt?.y ?? 0 };
  const t = (k: Key) => translate(locale, k);
  return (
    <>
      <div
        className="textlayer"
        style={{ cursor: active ? "text" : undefined }}
        onPointerDown={begin}
        onPointerMove={move}
        onPointerUp={release}
        onPointerCancel={release}
        onContextMenu={(e) => {
          if (!active) return;
          e.preventDefault();
          if (useStore.getState().textSel) void selectionWords().then(setWords);
          const p = at(e);
          setMenuAt({ x: p.x * zoom, y: p.y * zoom });
        }}
      >
        {rects.map(([x, y, w, h], i) => (
          <span key={i} className="textsel" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: h * zoom }} />
        ))}
      </div>
      {menu && (
        <div
          className="textmenu"
          role="menu"
          aria-label={t(hasSel ? "text.menu" : "text.pageMenu")}
          style={place}
          onPointerDown={(e) => e.stopPropagation()}
          onKeyDown={(e) => e.key === "Escape" && setMenuAt(null)}
          onClick={() => setMenuAt(null)}
        >
          {hasSel ? (
            <>
              <button role="menuitem" onClick={() => void copySelection()}>{t("text.copy")}</button>
              <button role="menuitem" onClick={() => selectPage(doc, page)}>{t("text.selectAll")}</button>
              <span role="status" className="count">{format(locale, "text.words", { n: words })}</span>
              <Tip label={t("cmd.highlight")} shortcuts={shortcutLabels(activeProfile(settings), "highlight", isMac())}><button role="menuitem" onClick={() => void markSelection("highlight")}>{t("cmd.highlight")}</button></Tip>
              <Tip label={t("cmd.underline")} shortcuts={shortcutLabels(activeProfile(settings), "underline", isMac())}><button role="menuitem" onClick={() => void markSelection("underline")}>{t("cmd.underline")}</button></Tip>
              <Tip label={t("cmd.strikeout")} shortcuts={shortcutLabels(activeProfile(settings), "strikeout", isMac())}><button role="menuitem" onClick={() => void markSelection("strikeout")}>{t("cmd.strikeout")}</button></Tip>
            </>
          ) : (
            <>
              {(["prevPage", "nextPage", "fitPage", "fitWidth", "zoomIn", "zoomOut"] as const).map((id) => (
                <button key={id} role="menuitem" onClick={() => run(id)}>{t(`cmd.${id}`)}</button>
              ))}
              <button role="menuitem" onClick={() => useStore.getState().setZoom(1)}>{t("text.zoom100")}</button>
            </>
          )}
        </div>
      )}
      {comment && (
        <textarea
          className="notebox"
          aria-label={t(comment.kind === "Text" ? "note.text" : "mark.comment")}
          autoFocus
          defaultValue={comment.contents}
          style={{ left: comment.rect[0] * zoom, top: (comment.rect[1] + comment.rect[3]) * zoom + 2, width: 220, height: 56 }}
          onPointerDown={(e) => e.stopPropagation()}
          onKeyDown={(e) => {
            if (e.key === "Escape") useStore.setState({ markComment: null });
            else if (e.key === "Enter" && !e.shiftKey) saveMarkComment(e.currentTarget.value);
          }}
          onBlur={(e) => saveMarkComment(e.currentTarget.value)}
        />
      )}
    </>
  );
}
