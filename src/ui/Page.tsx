import { memo, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { translate } from "../model/i18n";
import { tileGrid, TILE_SIZE } from "../model/tiles";
import { tileScale } from "../model/zoom";
import { resizeKeepingAspect, signatureRect } from "../model/signature";
import { moveAnnotation, resizeAnnotation, restyleAnnotation, annotate, deleteAnnotation, eraseAt, markArea, markText, loadFields, setField, placeSignature, applyMarkup, loadLinks, openLink, loadTile, inverseSearch, setCursor, hitText, loadTextRects, loadPageText, selectUnit, announceSelection, selectPage, copySelection, markSelection, moveSelection, commentMarkAt, saveMarkComment, loadNotes, editNote, selectionWords, run, useStore } from "../state/store";
import { isCollapsed, pageRanges, type CharPos } from "../model/textsel";
import { isInverseClick } from "../model/synctex";
import type { AnnotationItem, Link } from "../model/doc";
import type { FormField } from "../state/store";
import { isMarkup, isShape, NOTE_SIZE, regionOf, toPoints, type MarkupKind, type Pt, type ShapeKind, type Tool } from "../model/markup";
import { addPt, arrowDelta, boundsOf, clampPt, movedRect, pngAspect, resizedRect, shapeFromPoints } from "../model/keyboard";
import type { Key } from "../model/i18n";
import { isMac, shortcutLabels } from "../model/shortcuts";
import { activeProfile } from "../model/profiles";
import { Tip } from "./Tooltip";
import { useLinkPreview } from "./LinkPreview";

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
        if (fixed === undefined && isInverseClick(e, navigator.userAgent.includes("Mac"))) {
          const r = e.currentTarget.getBoundingClientRect();
          inverseSearch(doc, page, (e.clientX - r.left) / zoom, (e.clientY - r.top) / zoom);
        }
      }}
      onPointerMove={(e) => {
        if (fixed === undefined) {
          const r = e.currentTarget.getBoundingClientRect();
          setCursor(doc, page, (e.clientX - r.left) / zoom, (e.clientY - r.top) / zoom);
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

const round = (n: number) => Math.round(n);

function say(key: Key, vars: Record<string, number | string> = {}) {
  const text = Object.entries(vars).reduce((t, [k, v]) => t.replace(`{${k}}`, String(v)), translate(useStore.getState().locale, key));
  useStore.setState({ announce: text });
}

function commitShape(doc: number, page: number, kind: ShapeKind, [a, b, ...rest]: Pt[]) {
  if (kind === "ink") {
    if (!b) return false;
    annotate(doc, page, { kind, rect: boundsOf([a!, b, ...rest]), points: toPoints([a!, b, ...rest], 1), text: "" });
    return true;
  }
  const r = shapeFromPoints(a!, b!);
  if (kind === "line" || kind === "arrow") {
    if (r[2] <= 2 && r[3] <= 2) return false;
    annotate(doc, page, { kind, rect: r, points: toPoints([a!, b!], 1), text: "" });
    return true;
  }
  if (r[2] <= 2 || r[3] <= 2) return false;
  annotate(doc, page, { kind, rect: r, points: [], text: "" });
  return true;
}

const isRegion = (t: Tool | null): t is "highlight" | "underline" | "strikeout" | "redact" => t === "highlight" || t === "underline" || t === "strikeout" || t === "redact";
const textTool = (t: Tool | null) => t === null || t === "select" || isMarkup(t);

function commitRegion(doc: number, page: number, kind: "highlight" | "underline" | "strikeout" | "redact", r: [number, number, number, number]) {
  if (kind === "redact") {
    if (r[2] <= 2 || r[3] <= 2) return false;
    markArea(doc, page, r);
    return true;
  }
  if (r[2] <= 0 && r[3] <= 0) return false;
  applyMarkup(doc, page, r);
  return true;
}

function keyboardPlacement(e: KeyboardEvent<HTMLDivElement>, doc: number, page: number, size: { width: number; height: number }) {
  if (e.target !== e.currentTarget) return;
  if (textKeys(e, doc, page)) return;
  const s = useStore.getState();
  const sel = s.annotSel?.doc === doc && s.annotSel.page === page ? s.annotSel : null;
  const at = s.keys?.doc === doc && s.keys.page === page ? s.keys : null;
  const tool = s.tool;
  const delta = arrowDelta(e.key, e.shiftKey);
  const handle = () => e.preventDefault();

  if (e.key === "Escape") {
    if (at?.draft) {
      useStore.setState({ keys: { ...at, draft: null } });
      say("kb.cancelled");
    } else if (sel) {
      useStore.setState({ annotSel: null });
      say("kb.deselected");
    } else if (at) {
      useStore.setState({ keys: null });
      say("kb.cancelled");
    } else return;
    return handle();
  }
  if (e.key === "Delete" && sel) {
    deleteAnnotation(doc, page, sel.index);
    say("kb.deleted");
    return handle();
  }
  if (delta && sel) {
    const [x, y, w, h] = sel.rect;
    const by = [delta.x, delta.y];
    if (e.altKey) {
      resizeAnnotation(doc, page, [x + w / 2, y + h / 2], by);
      const rect = resizedRect(sel.rect, delta);
      useStore.setState({ annotSel: { ...sel, rect } });
      say("kb.resized", { w: round(rect[2]), h: round(rect[3]) });
    } else {
      moveAnnotation(doc, page, [x + w / 2, y + h / 2], by);
      const rect = movedRect(sel.rect, delta);
      useStore.setState({ annotSel: { ...sel, rect } });
      say("kb.moved", { x: round(rect[0]), y: round(rect[1]) });
    }
    return handle();
  }

  if (!tool || !(isShape(tool) || isRegion(tool) || tool === "eraser" || tool === "sign" || tool === "style")) return;
  const draft = at?.draft?.kind === tool ? at.draft : null;
  const cur = at ?? { x: size.width / 2, y: size.height / 2 };
  if (delta) {
    const next = clampPt(addPt(cur, delta), size);
    const points = draft?.kind === "ink" ? [...draft.points, next] : draft?.points ?? [];
    useStore.setState({ keys: { doc, page, x: next.x, y: next.y, draft: draft && { kind: draft.kind, points } } });
    say("kb.cursor", { x: round(next.x), y: round(next.y) });
    return handle();
  }
  if (e.key !== "Enter" && e.key !== " ") return;
  handle();
  const label = translate(s.locale, `cmd.${tool}` as Key);
  const where = { x: round(cur.x), y: round(cur.y) };
  if (tool === "eraser") {
    eraseAt(doc, page, cur.x, cur.y);
    return say("kb.erased", where);
  }
  if (tool === "sign") {
    const index = s.signature;
    const png = index === null ? undefined : s.signatures[index];
    if (index === null || png === undefined) return;
    placeSignature(doc, page, signatureRect(cur.x, cur.y, s.signWidth, pngAspect(png)), index);
    return say("kb.signed", where);
  }
  if (tool === "style") {
    restyleAnnotation(doc, page, [cur.x, cur.y]);
    return say("kb.styled", where);
  }
  if (tool === "note" || tool === "freetext") {
    const rect: [number, number, number, number] = tool === "note" ? [cur.x, cur.y, NOTE_SIZE, NOTE_SIZE] : [cur.x, cur.y, 120, 24];
    useStore.setState({ keys: { doc, page, x: cur.x, y: cur.y, draft: null }, keyText: { doc, page, kind: tool, rect } });
    return say("kb.noteText");
  }
  if (!isShape(tool) && !isRegion(tool)) return;
  if (!draft) {
    useStore.setState({ keys: { doc, page, x: cur.x, y: cur.y, draft: { kind: tool, points: [cur] } } });
    return say("kb.started", { tool: label, ...where });
  }
  const pts = draft.kind === "ink" ? draft.points : [draft.points[0]!, cur];
  useStore.setState({ keys: { doc, page, x: cur.x, y: cur.y, draft: null } });
  const added = isShape(draft.kind) ? commitShape(doc, page, draft.kind, pts) : isRegion(draft.kind) && commitRegion(doc, page, draft.kind, shapeFromPoints(pts[0]!, cur));
  if (added) say("kb.added", { tool: label });
}

function textKeys(e: KeyboardEvent<HTMLDivElement>, doc: number, page: number): boolean {
  const s = useStore.getState();
  const mod = e.ctrlKey || e.metaKey;
  const key = e.key.toLowerCase();
  const mine = s.textSel?.doc === doc;
  const dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
  if (mod && !e.altKey && !e.shiftKey && key === "a") return (e.preventDefault(), selectPage(doc, page), true);
  if (mod && !e.altKey && !e.shiftKey && key === "c" && mine) return (e.preventDefault(), void copySelection(), true);
  if (e.key === "Escape" && mine) return (e.preventDefault(), useStore.setState({ textSel: null }), true);
  if (dir && e.shiftKey && !e.altKey && (mine || s.tool === "select")) return (e.preventDefault(), void moveSelection(doc, page, dir, mod), true);
  return false;
}

type TextDrag = { anchor: CharPos | null; queue: Promise<void>; seq: number; multi: boolean; at: { x: number; y: number } };

/** REQ-NFR-310 */
function PageText({ doc, rev, page }: { doc: number; rev: number; page: number }) {
  const [text, setText] = useState("");
  useEffect(() => {
    let live = true;
    void loadPageText(doc, page, () => live).then((t) => live && setText(t));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  return text ? <div className="sr-only">{text}</div> : null;
}

function TextLayer({ doc, rev, page, zoom }: { doc: number; rev: number; page: number; zoom: number }) {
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
  const at = (e: React.PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: (e.clientX - r.left) / zoom, y: (e.clientY - r.top) / zoom };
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
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[id^="page-"]');
    const target = el ? Number(el.id.slice(5)) : page;
    const r = (el ?? e.currentTarget).getBoundingClientRect();
    const seq = ++d.seq;
    const x = (e.clientX - r.left) / zoom;
    const y = (e.clientY - r.top) / zoom;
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
  const place = !hasSel ? { left: menuAt?.x ?? 0, top: menuAt?.y ?? 0 } : first ? (first[1] * zoom < 40 ? { left: first[0] * zoom, top: (last ? last[1] + last[3] : 0) * zoom + 4 } : { left: first[0] * zoom, top: first[1] * zoom - 4, transform: "translateY(-100%)" }) : { left: menuAt?.x ?? 0, top: menuAt?.y ?? 0 };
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
          const p = at(e as unknown as React.PointerEvent<HTMLDivElement>);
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
              <span role="status" className="count">{t("text.words").replace("{n}", String(words))}</span>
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

/** REQ-ANN-85, REQ-ANN-90, REQ-ANN-95: with the select tool, click a sticky note to edit its text, drag it to move it, drag its corner to resize it. */
export function Notes({ doc, rev, page, zoom, width, height }: { doc: number; rev: number; page: number; zoom: number; width: number; height: number }) {
  const tool = useStore((s) => s.tool);
  const locale = useStore((s) => s.locale);
  const [notes, setNotes] = useState<Awaited<ReturnType<typeof loadNotes>>>([]);
  const [grab, setGrab] = useState<{ i: number; px: number; py: number; dx: number; dy: number; size: boolean } | null>(null);
  useEffect(() => {
    let live = true;
    loadNotes(doc, page).then((l) => live && setNotes(l), () => live && setNotes([]));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  if (tool && tool !== "select") return null;
  return (
    <>
      {notes.map((n, i) => {
        const [x, y, w, h] = n.rect;
        const g = grab?.i === i ? grab : null;
        const [dx, dy] = g ? [g.dx, g.dy] : [0, 0];
        const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi);
        const start = (size: boolean) => (e: React.PointerEvent<HTMLElement>) => {
          e.stopPropagation();
          e.currentTarget.setPointerCapture(e.pointerId);
          setGrab({ i, px: e.clientX, py: e.clientY, dx: 0, dy: 0, size });
        };
        return (
          <div
            key={n.index}
            role="button"
            tabIndex={0}
            className="notehit"
            aria-label={`${translate(locale, "note.text")}: ${n.contents}`}
            style={{ left: x * zoom + (g?.size ? 0 : dx), top: y * zoom + (g?.size ? 0 : dy), width: w * zoom + (g?.size ? dx : 0), height: h * zoom + (g?.size ? dy : 0) }}
            onPointerDown={start(false)}
            onPointerMove={(e) => {
              if (!g) return;
              const mx = e.clientX - g.px;
              const my = e.clientY - g.py;
              setGrab(g.size ? { ...g, dx: Math.max(mx, 8 - w * zoom), dy: Math.max(my, 8 - h * zoom) } : { ...g, dx: clamp(mx, -x * zoom, (width - x - w) * zoom), dy: clamp(my, -y * zoom, (height - y - h) * zoom) });
            }}
            onPointerUp={() => {
              setGrab(null);
              if (!g) return;
              const by = [g.dx / zoom, g.dy / zoom];
              if (g.size) resizeAnnotation(doc, page, n.at, by);
              else if (Math.hypot(g.dx, g.dy) < 3) editNote(doc, n);
              else moveAnnotation(doc, page, n.at, by);
            }}
            onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), editNote(doc, n))}
          >
            <span className="notegrip" onPointerDown={start(true)} />
          </div>
        );
      })}
    </>
  );
}

function KeyCursor({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const keys = useStore((s) => s.keys);
  const announce = useStore((s) => s.announce);
  const live = useStore((s) => s.current === page && s.active === doc);
  const at = keys?.doc === doc && keys.page === page ? keys : null;
  return (
    <>
      {at && <span className="mark cur" style={{ left: at.x * zoom - 4, top: at.y * zoom - 4, width: 8, height: 8 }} />}
      {live && <span role="status" aria-live="polite" className="sr-only">{announce}</span>}
    </>
  );
}

function SyncMark({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const sync = useStore((s) => s.synctex);
  if (!sync || sync.doc !== doc || sync.page !== page) return null;
  const [x, y, w, ht] = sync.rect;
  return <span className="mark cur" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: Math.max(ht, 2) * zoom }} />;
}

function Backdrop({ doc, rev, page, width, height }: Omit<Props, "zoom" | "active">) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let live = true;
    loadTile(doc, rev, page, TILE_SIZE / Math.max(width, height), 0, 0, true, () => live).then((img) => {
      const c = ref.current;
      if (!live || !img || !c) return;
      c.width = img.width;
      c.height = img.height;
      c.getContext("2d")!.putImageData(img, 0, 0);
    });
    return () => {
      live = false;
    };
  }, [doc, rev, page, width, height]);
  return <canvas ref={ref} className="backdrop" style={{ position: "absolute", left: 0, top: 0, width: "100%", height: "100%" }} />;
}

function TileCanvas({ doc, rev, page, scale, x, y, w, h, css }: Omit<Props, "width" | "height" | "zoom"> & { scale: number; x: number; y: number; w: number; h: number; css: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const io = new IntersectionObserver(([e]) => e?.isIntersecting && setSeen(true), { root: c.closest(".view, .sidebar"), rootMargin: "200px" });
    io.observe(c);
    return () => io.disconnect();
  }, []);
  useEffect(() => {
    if (!seen) return;
    let live = true;
    loadTile(doc, rev, page, scale, x, y, true, () => live).then((img) => {
      const c = ref.current;
      if (!live || !img || !c) return;
      c.width = img.width;
      c.height = img.height;
      c.style.width = `${img.width * css}px`;
      c.style.height = `${img.height * css}px`;
      c.getContext("2d")!.putImageData(img, 0, 0);
    });
    return () => {
      live = false;
    };
  }, [seen, doc, rev, page, scale, x, y, css]);
  return <canvas ref={ref} style={{ position: "absolute", left: x * TILE_SIZE * css, top: y * TILE_SIZE * css, width: w * css, height: h * css }} />;
}

export function Links({ doc, rev, page, zoom }: { doc: number; rev: number; page: number; zoom: number }) {
  const [links, setLinks] = useState<Link[]>([]);
  useEffect(() => {
    let live = true;
    loadLinks(doc, page).then((l) => live && setLinks(l), () => live && setLinks([]));
    return () => {
      live = false;
    };
  }, [doc, rev, page]);
  return (
    <>
      {links.map((l, i) => (
        <LinkBox key={i} doc={doc} rev={rev} link={l} zoom={zoom} />
      ))}
    </>
  );
}

/** REQ-VIW-250, REQ-VIW-260, REQ-VIW-280, REQ-VIW-285: a web link names its address in a native tooltip; an internal link shows a preview of its target. */
function LinkBox({ doc, rev, link, zoom }: { doc: number; rev: number; link: Link; zoom: number }) {
  const jumpTo = useStore((s) => s.jumpTo);
  const locale = useStore((s) => s.locale);
  const t = link.target;
  const preview = useLinkPreview(doc, rev, t.kind === "page" ? t : null);
  return (
    <>
      <a
        className="link"
        role="link"
        {...(t.kind === "uri" ? { title: t.uri } : { "aria-label": `${translate(locale, "link.toPage")} ${t.page + 1}` })}
        {...preview.handlers}
        onClick={() => (t.kind === "page" ? jumpTo(t.page, t.top) : void openLink(t.uri))}
        style={{ left: link.x * zoom, top: link.y * zoom, width: link.width * zoom, height: link.height * zoom }}
      />
      {preview.popup}
    </>
  );
}

export function Fields({ doc, rev, page, zoom }: { doc: number; rev: number; page: number; zoom: number }) {
  const ribbon = useStore((s) => s.ribbon);
  const [fields, setFields] = useState<FormField[]>([]);
  useEffect(() => {
    if (ribbon !== "forms") return setFields([]);
    let live = true;
    loadFields(doc, rev, page).then((f) => live && setFields(f), () => live && setFields([]));
    return () => {
      live = false;
    };
  }, [doc, rev, page, ribbon]);
  const pending = useRef<number | null>(null);
  useEffect(() => {
    if (pending.current === null) return;
    document.querySelector<HTMLElement>(`[data-field="${pending.current}"]`)?.focus();
    pending.current = null;
  }, [fields]);
  const tab = (e: KeyboardEvent<HTMLElement>, i: number, changed: boolean) => {
    const next = fields[i + (e.shiftKey ? -1 : 1)];
    if (e.key !== "Tab" || !next) return;
    e.preventDefault();
    pending.current = changed ? next.id : null;
    document.querySelector<HTMLElement>(`[data-field="${next.id}"]`)?.focus();
  };
  return (
    <>
      {fields.map((f, i) => {
        const style = { left: f.rect[0] * zoom, top: f.rect[1] * zoom, width: f.rect[2] * zoom, height: f.rect[3] * zoom };
        return f.kind === "checkbox" || f.kind === "radio" ? (
          <input key={`${f.id}-${rev}`} type={f.kind} name={f.kind === "radio" ? f.name : undefined} className="field" data-field={f.id} aria-label={f.name} style={style} defaultChecked={f.checked} onKeyDown={(e) => tab(e, i, false)} onChange={(e) => setField(doc, f.id, e.target.checked ? "on" : "")} />
        ) : f.kind === "choice" ? (
          <select key={`${f.id}-${rev}`} className="field" data-field={f.id} aria-label={f.name} style={style} defaultValue={f.value} onKeyDown={(e) => tab(e, i, false)} onChange={(e) => setField(doc, f.id, e.target.value)}>
            <option value="" />
            {f.options.map((o) => (
              <option key={o} value={o}>{o}</option>
            ))}
          </select>
        ) : f.multiline ? (
          <textarea
            key={`${f.id}-${rev}`}
            className="field"
            data-field={f.id}
            aria-label={f.name}
            style={{ ...style, fontSize: Math.max(8, 12 * zoom), resize: "none" }}
            defaultValue={f.value}
            onKeyDown={(e) => tab(e, i, e.currentTarget.value !== f.value)}
            onBlur={(e) => e.target.value !== f.value && setField(doc, f.id, e.target.value)}
          />
        ) : (
          <input
            key={`${f.id}-${rev}`}
            className="field"
            data-field={f.id}
            aria-label={f.name}
            style={{ ...style, fontSize: Math.max(8, f.rect[3] * zoom - 6) }}
            defaultValue={f.value}
            onBlur={(e) => e.target.value !== f.value && setField(doc, f.id, e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              tab(e, i, e.currentTarget.value !== f.value);
            }}
          />
        );
      })}
    </>
  );
}

function AnnotMark({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const sel = useStore((s) => s.annotSel);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    ref.current?.scrollIntoView({ block: "center" });
  }, [sel]);
  if (!sel || sel.doc !== doc || sel.page !== page) return null;
  const [x, y, w, ht] = sel.rect;
  return <span ref={ref} className="mark cur" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: Math.max(ht, 2) * zoom }} />;
}

function Marks({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const find = useStore((s) => s.find);
  if (!find || find.doc !== doc) return null;
  return (
    <>
      {find.hits.flatMap((h, hi) =>
        h.page !== page
          ? []
          : h.rects.map(([x, y, w, ht], i) => (
              <span key={`${hi}-${i}`} className={hi === find.index ? "mark cur" : "mark"} style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: ht * zoom }} />
            )),
      )}
    </>
  );
}

export function RedactMarks({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const marks = useStore((s) => s.redactMarks[doc]);
  return (
    <>
      {marks?.map(({ page: p, rect: [x, y, w, ht] }, i) =>
        p !== page ? null : <span key={i} className="redactmark" style={{ left: x * zoom, top: y * zoom, width: w * zoom, height: ht * zoom }} />,
      )}
    </>
  );
}

export function Drag({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const tool = useStore((s) => s.tool);
  const locale = useStore((s) => s.locale);
  const [drag, setDrag] = useState<{ a: Pt; b: Pt } | null>(null);
  const done = useRef(false);
  const [trail, setTrail] = useState<Pt[]>([]);
  const [pending, setPending] = useState<{ kind: ShapeKind; rect: [number, number, number, number] } | null>(null);
  const keyText = useStore((s) => s.keyText);
  const keyNote = keyText?.doc === doc && keyText.page === page ? keyText : null;
  const note = pending ?? keyNote;
  useEffect(() => {
    done.current = false;
  }, [keyText]);
  if (!tool || tool === "sign" || tool === "select" || isMarkup(tool)) return null;
  const at = (e: React.MouseEvent<HTMLDivElement>): Pt => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const box = drag && regionOf(drag.a, drag.b, 1);
  const shape = isShape(tool) ? tool : null;
  const finish = (text: string) => {
    if (done.current) return;
    done.current = true;
    if (note && text.trim()) annotate(doc, page, { kind: note.kind, rect: note.rect, points: [], text });
    setPending(null);
    useStore.setState({ keyText: null });
  };
  return (
    <div
      className="drag"
      onPointerDown={(e) => {
        if (pending) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        setDrag({ a: at(e), b: at(e) });
        if (shape === "ink" || shape === "line" || shape === "arrow") setTrail([at(e)]);
      }}
      onPointerMove={(e) => {
        if (!drag) return;
        setDrag({ ...drag, b: at(e) });
        if (shape === "ink") {
          const p = at(e);
          setTrail((t) => [...t, p]);
        }
        else if (shape === "line" || shape === "arrow") setTrail([drag.a, at(e)]);
      }}
      onPointerUp={(e) => {
        const r = drag && regionOf(drag.a, at(e), zoom);
        setDrag(null);
        if (!r) return;
        if (tool === "move" && drag) return moveAnnotation(doc, page, [drag.a.x / zoom, drag.a.y / zoom], [(at(e).x - drag.a.x) / zoom, (at(e).y - drag.a.y) / zoom]);
        if (tool === "resize" && drag) return resizeAnnotation(doc, page, [drag.a.x / zoom, drag.a.y / zoom], [(at(e).x - drag.a.x) / zoom, (at(e).y - drag.a.y) / zoom]);
        if (tool === "eraser") return eraseAt(doc, page, r[0], r[1]);
        if (tool === "style") return restyleAnnotation(doc, page, [r[0], r[1]]);
        if (tool === "redact.markText") return void markText(doc, page, r);
        if (tool === "redact") {
          if (r[2] > 2 && r[3] > 2) markArea(doc, page, r);
        } else if (shape === "ink") {
          if (trail.length > 1) annotate(doc, page, { kind: "ink", rect: r, points: toPoints(trail, zoom), text: "" });
          setTrail([]);
        } else if (shape === "line" || shape === "arrow") {
          if (drag && (r[2] > 2 || r[3] > 2)) annotate(doc, page, { kind: shape, rect: r, points: toPoints([drag.a, at(e)], zoom), text: "" });
          setTrail([]);
        } else if (shape === "note") (done.current = false, setPending({ kind: "note", rect: [r[0], r[1], NOTE_SIZE, NOTE_SIZE] }));
        else if (shape === "freetext") (done.current = false, setPending({ kind: "freetext", rect: [r[0], r[1], Math.max(r[2], 120), Math.max(r[3], 24)] }));
        else if (shape) {
          if (r[2] > 2 && r[3] > 2) annotate(doc, page, { kind: shape, rect: r, points: [], text: "" });
        }
      }}
    >
      {box && !shape?.match(/^(ink|note|line|arrow)$/) && <div className="dragbox" style={{ left: box[0], top: box[1], width: box[2], height: box[3] }} />}
      {trail.length > 1 && (
        <svg className="trail">
          <polyline points={trail.map((p) => `${p.x},${p.y}`).join(" ")} />
        </svg>
      )}
      {note && (
        <textarea
          className="notebox"
          aria-label={translate(locale, "note.text")}
          autoFocus
          style={{ left: note.rect[0] * zoom, top: note.rect[1] * zoom, width: Math.max(note.rect[2] * zoom, 140), height: Math.max(note.rect[3] * zoom, 48) }}
          onPointerDown={(e) => e.stopPropagation()}
          onKeyDown={(e) => {
            if (e.key === "Escape") (setPending(null), useStore.setState({ keyText: null }));
            else if (e.key === "Enter" && !e.shiftKey) finish(e.currentTarget.value);
          }}
          onBlur={(e) => finish(e.currentTarget.value)}
        />
      )}
    </div>
  );
}

function SignGhost({ doc, page, zoom }: { doc: number; page: number; zoom: number }) {
  const tool = useStore((s) => s.tool);
  const png = useStore((s) => (s.signature === null ? undefined : s.signatures[s.signature]));
  const index = useStore((s) => s.signature);
  const locale = useStore((s) => s.locale);
  const width = useStore((s) => s.signWidth);
  const [pos, setPos] = useState<Pt | null>(null);
  const [aspect, setAspect] = useState(2);
  const [placed, setPlaced] = useState<{ x: number; y: number; w: number } | null>(null);
  const grab = useRef<{ x: number; y: number; w: number; px: number; py: number; move: boolean } | null>(null);
  useEffect(() => {
    if (tool !== "sign") setPlaced(null);
  }, [tool]);
  if (tool !== "sign" || png === undefined || index === null) return null;
  const src = `data:image/png;base64,${png}`;
  const at = (e: React.MouseEvent<HTMLDivElement>): Pt => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const commit = () => placed && placeSignature(doc, page, [placed.x, placed.y, placed.w, placed.w / aspect], index);
  if (placed) {
    return (
      <div
        className="drag signghost placed"
        tabIndex={0}
        ref={(el) => el?.focus()}
        onKeyDown={(e) => (e.key === "Enter" ? commit() : e.key === "Escape" && setPlaced(null))}
        onContextMenu={(e) => (e.preventDefault(), setPlaced(null))}
        onPointerMove={(e) => {
          const g = grab.current;
          if (!g) return;
          const dx = (e.clientX - g.px) / zoom;
          const dy = (e.clientY - g.py) / zoom;
          setPlaced(g.move ? { x: Math.max(0, g.x + dx), y: Math.max(0, g.y + dy), w: g.w } : { x: g.x, y: g.y, w: resizeKeepingAspect(g.w, dx) });
        }}
        onPointerUp={() => (grab.current = null)}
      >
        <div
          className="sigbox"
          style={{ left: placed.x * zoom, top: placed.y * zoom, width: placed.w * zoom, height: (placed.w / aspect) * zoom }}
          onPointerDown={(e) => {
            e.currentTarget.parentElement?.setPointerCapture(e.pointerId);
            grab.current = { ...placed, px: e.clientX, py: e.clientY, move: true };
          }}
        >
          <img alt="" src={src} />
          <span
            className="grip"
            onPointerDown={(e) => {
              e.stopPropagation();
              e.currentTarget.parentElement?.parentElement?.setPointerCapture(e.pointerId);
              grab.current = { ...placed, px: e.clientX, py: e.clientY, move: false };
            }}
          />
          <Tip label={translate(locale, "sign.place")}><button className="apply" aria-label={translate(locale, "sign.place")} onPointerDown={(e) => e.stopPropagation()} onClick={commit}>✓</button></Tip>
        </div>
      </div>
    );
  }
  return (
    <div
      className="drag signghost"
      onPointerMove={(e) => setPos(at(e))}
      onPointerLeave={() => setPos(null)}
      onClick={(e) => {
        const p = at(e);
        const [x, y, w] = signatureRect(p.x / zoom, p.y / zoom, width, aspect);
        setPlaced({ x, y, w });
      }}
      onContextMenu={(e) => (e.preventDefault(), useStore.setState({ tool: null }))}
    >
      {pos && (
        <img
          alt=""
          src={src}
          onLoad={(e) => setAspect(e.currentTarget.naturalWidth / e.currentTarget.naturalHeight)}
          style={{ left: pos.x - (width * zoom) / 2, top: pos.y - (width * zoom) / aspect / 2, width: width * zoom }}
        />
      )}
    </div>
  );
}
