import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { z } from "zod";
import { AnnotationItem, DocInfo, Link, OutlineItem, SearchHit, ReloadFailed, TextWord } from "../model/doc";
import { OcrStatus } from "../model/ocrComponents";

const listenHere = <T>(event: string, cb: (e: { payload: T }) => void) => listen<T>(event, cb, { target: getCurrentWindow().label });
const invokeAs = async <T>(schema: z.ZodType<T>, cmd: string, args?: Record<string, unknown>): Promise<T> =>
  schema.parse(await (args === undefined ? invoke(cmd) : invoke(cmd, args)));
const listenAs = <T>(schema: z.ZodType<T>, event: string, cb: (payload: T) => void) =>
  listenHere<unknown>(event, (e) => cb(schema.parse(e.payload)));

const Rect = z.tuple([z.number(), z.number(), z.number(), z.number()]);

const TabGroupIn = z.object({ id: z.string(), name: z.string(), color: z.string(), collapsed: z.boolean() });
const SessionRestored = z.object({
  tabs: z.array(z.object({ doc: z.number(), path: z.string(), title: z.string(), name: z.string().optional(), status: z.enum(["open", "pending", "missing"]), group: z.string().nullable(), pinned: z.boolean(), page: z.number(), zoom: z.number() })),
  groups: z.array(TabGroupIn),
  active: z.number().nullable(),
});
export type SessionRestored = z.infer<typeof SessionRestored>;
export type SessionSave = { tabs: { doc: number; group: string | null; pinned: boolean; page: number; zoom: number; name?: string }[]; groups: { id: string; name: string; color: string; collapsed: boolean }[]; active: number | null };
export type SessionStart = "restore" | "ask" | "empty";

const SavedGroup = z.object({ id: z.string(), name: z.string(), color: z.string(), count: z.number() });
export type SavedGroup = z.infer<typeof SavedGroup>;

const DocProps = z.object({
  version: z.string(),
  pages: z.number(),
  firstPageSize: z.tuple([z.number(), z.number()]).nullable(),
  fileSize: z.number(),
  encrypted: z.boolean(),
  tagged: z.boolean(),
  pdfa: z.string(),
  conflicts: z.array(z.object({ field: z.enum(["title", "author", "subject", "keywords"]), info: z.string(), xmp: z.string() })),
});
export type DocProps = z.infer<typeof DocProps>;

const PdfaBlocker = z.object({ page: z.number().nullable(), code: z.string(), detail: z.string(), removable: z.boolean() });
export type PdfaBlocker = z.infer<typeof PdfaBlocker>;
const PdfaCheck = z.object({ blockers: z.array(PdfaBlocker), ghostscript: z.boolean() });

const FormField = z.object({
  id: z.number(),
  kind: z.enum(["text", "checkbox", "radio", "choice"]),
  name: z.string(),
  value: z.string(),
  checked: z.boolean(),
  multiline: z.boolean(),
  rect: Rect,
  options: z.array(z.string()),
});
export type FormField = z.infer<typeof FormField>;

export type RedactPage = { page: number; rects: [number, number, number, number][] };
const RedactResult = z.object({ raster_pages: z.array(z.number()) });

const TextSpan = z.object({ text: z.string(), rects: z.array(Rect), count: z.number() });
export type TextSpan = z.infer<typeof TextSpan>;

export type AnnotationSpec = { kind: string; rect: number[]; points: number[][]; text: string; rgb: number[]; width: number; opacity: number };

const ComponentProgress = z.object({ id: z.string(), done: z.number(), total: z.number() });
const OcrProgress = z.object({ doc: z.number(), done: z.number(), total: z.number() });
const SyncTarget = z.object({ doc: z.number(), page: z.number(), rect: Rect });
export type SyncTarget = z.infer<typeof SyncTarget>;
const SynctexError = z.object({ code: z.string(), detail: z.string() });
const DocFlag = z.object({ doc: z.number() });
const Dirty = DocFlag.extend({ dirty: z.boolean() });
const PasswordRequired = z.object({ doc: z.number(), name: z.string() });
const OpenFailed = z.object({ name: z.string(), code: z.string() });

export const docOpen = () => invoke<void>("doc_open");
export const docUnlock = (doc: number, password: string) => invoke<void>("doc_unlock", { doc, password });
export const appReady = () => invokeAs(SessionRestored.nullable(), "app_ready");
export const sessionSave = (session: SessionSave) => invoke<void>("session_save", { session });
export const sessionStartGet = () => invoke<SessionStart>("session_start_get");
export const sessionStartSet = (mode: SessionStart) => invoke<void>("session_start_set", { mode });
export const sessionRestoreLast = () => invokeAs(SessionRestored.nullable(), "session_restore_last");
export const groupSave = (session: SessionSave) => invoke<void>("group_save", { session });
export const groupSavedList = () => invokeAs(z.array(SavedGroup), "group_saved_list");
export const groupSavedOpen = (id: string) => invokeAs(SessionRestored.nullable(), "group_saved_open", { id });
export const groupSavedDelete = (id: string) => invoke<void>("group_saved_delete", { id });
export const sessionAskPending = () => invoke<boolean>("session_ask_pending");
export const docLinks = (doc: number, page: number) => invokeAs(z.array(Link), "doc_links", { doc, page });
export const docOutline = (doc: number) => invokeAs(z.array(OutlineItem), "doc_outline", { doc });
export const docMarkup = (doc: number, page: number, kind: string, region: number[], rgb: number[]) =>
  invoke<void>("doc_markup", { doc, page, kind, region, rgb });
export const docAnnotate = (doc: number, page: number, spec: AnnotationSpec) => invoke<void>("doc_annotate", { doc, page, spec });
export const docAnnotationRemove = (doc: number, page: number, x: number, y: number) => invoke<void>("doc_annotation_remove", { doc, page, x, y });
export const docAnnotationMove = (doc: number, page: number, at: number[], by: number[]) => invoke<void>("doc_annotation_move", { doc, page, at, by });
export const docAnnotationResize = (doc: number, page: number, at: number[], by: number[]) => invoke<void>("doc_annotation_resize", { doc, page, at, by });
export const docAnnotations = (doc: number) => invokeAs(z.array(AnnotationItem), "doc_annotations", { doc });
export const docAnnotationDelete = (doc: number, page: number, index: number) => invoke<void>("doc_annotation_delete", { doc, page, index });
export const docAnnotationContents = (doc: number, page: number, index: number, contents: string) => invoke<void>("doc_annotation_contents", { doc, page, index, contents });
export const docAnnotationReply = (doc: number, page: number, index: number, contents: string) => invoke<void>("doc_annotation_reply", { doc, page, index, contents });
export const docAnnotationStyle = (doc: number, page: number, at: number[], rgb: number[] | null, fill: number[] | null | undefined, width: number, opacity: number, fontSize?: number, border?: number[] | null) =>
  invoke<void>("doc_annotation_style", { doc, page, at, rgb, fill: fill ?? null, keepFill: fill === undefined, width, opacity, fontSize: fontSize ?? null, border: border ?? null, keepBorder: border === undefined });
export const docSigned = (doc: number) => invoke<boolean>("doc_signed", { doc });
export const docOcr = (doc: number, pages: number[], langs: string[], force: boolean) => invoke<number>("doc_ocr", { doc, pages, langs, force });
export const ocrLanguages = () => invoke<string[]>("ocr_languages");
export const ocrCancel = () => invoke<void>("ocr_cancel");
export const componentsStatus = () => invokeAs(OcrStatus, "components_status");
export const componentsInstall = (ids: string[]) => invoke<void>("components_install", { ids });
export const componentsRemove = (ids: string[]) => invoke<void>("components_remove", { ids });
export const componentsCancel = () => invoke<void>("components_cancel");
export const onComponentProgress = (cb: (p: z.infer<typeof ComponentProgress>) => void) =>
  listenAs(ComponentProgress, "ocr:component_progress", cb);
export const onOcrProgress = (cb: (p: z.infer<typeof OcrProgress>) => void) =>
  listenAs(OcrProgress, "ocr:progress", cb);
export const sigList = () => invoke<string[]>("sig_list");
export const sigAdd = (png: string) => invoke<string[]>("sig_add", { png });
export const sigRemove = (index: number) => invoke<string[]>("sig_remove", { index });
export const docPlaceSignature = (doc: number, page: number, rect: number[], index: number) => invoke<void>("doc_place_signature", { doc, page, rect, index });
export const docMetadata = (doc: number) => invoke<string[]>("doc_metadata", { doc });
export const docProperties = (doc: number) => invokeAs(DocProps, "doc_properties", { doc });
export const docXmp = (doc: number) => invoke<string>("doc_xmp", { doc });
export const setWindowTitle = async (title: string) => getCurrentWindow().setTitle(title);
export const windowLabel = () => getCurrentWindow().label;
export const windowClose = () => getCurrentWindow().close();
export const windowFocus = () => getCurrentWindow().setFocus();
export const windowNew = () => invoke<void>("window_new");
export const tabDetach = (doc: number) => invoke<void>("tab_detach", { doc });
export const tabAdopt = (doc: number) => invokeAs(DocInfo, "tab_adopt", { doc });
// REQ-TAB-140
export const tabMove = (doc: number) => invoke<void>("tab_move", { doc });
export const onTabIncoming = (cb: (doc: number) => void) => listenHere<number>("tab:incoming", (e) => cb(e.payload));
export const docSetMetadata = (doc: number, values: string[]) => invoke<void>("doc_set_metadata", { doc, values });
export const docPdfaCheck = (doc: number, unicode: boolean) => invokeAs(PdfaCheck, "doc_pdfa_check", { doc, unicode });
export const docPdfaConvert = (doc: number, ghostscript: boolean, unicode: boolean, confirmed: boolean) => invoke<string[] | null>("doc_pdfa_convert", { doc, ghostscript, unicode, confirmed });
export const docFormFields = (doc: number) => invokeAs(z.array(z.array(FormField)), "doc_form_fields", { doc });
export const docFormSet = (doc: number, id: number, value: string) => invoke<void>("doc_form_set", { doc, id, value });
export const docFormReset = (doc: number) => invoke<void>("doc_form_reset", { doc });
export const docFormFlatten = (doc: number) => invoke<void>("doc_form_flatten", { doc });
export const docRedact = (doc: number, pages: RedactPage[], sanitize: boolean, confirmed: boolean, fill: [number, number, number]) =>
  invokeAs(RedactResult, "doc_redact", { doc, pages, sanitize, confirmed, fill });
export const docCharAt = (doc: number, page: number, point: [number, number]) => invoke<number | null>("doc_char_at", { doc, page, point });
export const docTextSpan = (doc: number, page: number, start: number, end: number) =>
  invokeAs(TextSpan, "doc_text_span", { doc, page, start, end });
// REQ-VIW-285
export const docTextWords = (doc: number, page: number) => invokeAs(z.array(TextWord), "doc_text_words", { doc, page });
export const docUnitBounds = (doc: number, page: number, index: number, unit: "word" | "line") => invoke<[number, number] | null>("doc_unit_bounds", { doc, page, index, unit });
export const docMarkupRects = (doc: number, page: number, kind: "highlight" | "underline" | "strikeout", rects: [number, number, number, number][], rgb: number[]) =>
  invoke<void>("doc_markup_rects", { doc, page, kind, rects, rgb });
export const docTextRects = (doc: number, page: number, region: number[]) => invoke<[number, number, number, number][]>("doc_text_rects", { doc, page, region });
export const docPageEdit = (doc: number, pages: number[], edit: "rotateCw" | "rotateCcw") => invoke<void>("doc_page_edit", { doc, pages, edit });
export const docPagesDelete = (doc: number, pages: number[]) => invoke<void>("doc_pages_delete", { doc, pages });
export const docPagesMove = (doc: number, pages: number[], to: number) => invoke<void>("doc_pages_move", { doc, pages, to });
export const docPagesInsertBlank = (doc: number, at: number) => invoke<void>("doc_pages_insert_blank", { doc, at });
export const docPagesInsertFiles = (doc: number, at: number) => invoke<boolean>("doc_pages_insert_files", { doc, at });
export const filesMerge = () => invoke<boolean>("files_merge");
export const docPagesExtract = (doc: number, pages: number[]) => invoke<boolean>("doc_pages_extract", { doc, pages });
export const docPagesSplit = (doc: number, groups: number[][]) => invoke<boolean>("doc_pages_split", { doc, groups });
export const appPrint = () => invoke<void>("app_print");
export const docUndo = (doc: number) => invoke<void>("doc_undo", { doc });
export const docSearch = (doc: number, query: string, matchCase: boolean) => invokeAs(z.array(SearchHit), "doc_search", { doc, query, matchCase });
export const openUri = (uri: string, message: string, labels: string[]) => invoke<void>("open_uri", { uri, message, labels });
export const synctexInverse = (doc: number, page: number, x: number, y: number) => invoke<void>("synctex_inverse", { doc, page, x, y });
export const authorGet = () => invoke<string>("author_get");
export const languageGet = () => invoke<string>("language_get");
export const languageSet = (language: string) => invoke<void>("language_set", { language });
export const menuSet = (locale: string, keys: Record<string, string>, disabled: string[]) => invoke<void>("menu_set", { locale, keys, disabled });
export const onMenuCommand = (cb: (id: string) => void) => listenHere<string>("menu:command", (e) => cb(e.payload));
export const authorSet = (author: string) => invoke<void>("author_set", { author });
export const synctexEditorGet = () => invoke<string[]>("synctex_editor_get");
export const synctexEditorSet = (editor: string[], locale: string) => invoke<void>("synctex_editor_set", { editor, locale });
export const onSynctexTarget = (cb: (t: SyncTarget) => void) => listenAs(SyncTarget, "synctex:target", cb);
export const onSynctexError = (cb: (e: z.infer<typeof SynctexError>) => void) => listenAs(SynctexError, "synctex:error", cb);
export const recentList = () => invokeAs(z.array(z.string()), "recent_list");
export const recentOpen = (index: number) => invoke<void>("recent_open", { index });
export const docView = (doc: number) => invokeAs(z.tuple([z.number(), z.number()]).nullable(), "doc_view", { doc });
export const docSetView = (doc: number, page: number, zoom: number) => invoke<void>("doc_set_view", { doc, page, zoom });
export const tabLoad = (doc: number) => invoke<void>("tab_load", { doc });
export const tabRelocate = (doc: number) => invoke<boolean>("tab_relocate", { doc });
export const tabReopen = () => invoke<number | null>("tab_reopen");
export const docClose = (doc: number, message: string, labels: string[]) => invoke<boolean>("doc_close", { doc, message, labels });
export const docSave = (doc: number) => invoke<void>("doc_save", { doc });
export const docSaveAs = (doc: number, suffix?: string) => invoke<boolean>("doc_save_as", { doc, suffix });
export const docLiveSet = (doc: number, on: boolean) => invoke<void>("doc_live_set", { doc, on });
export const docReloadDisk = (doc: number) => invoke<void>("doc_reload_disk", { doc });
export const settleGet = () => invoke<number>("settle_get");
export const settleSet = (ms: number) => invoke<void>("settle_set", { ms });
export const docRedo = (doc: number) => invoke<void>("doc_redo", { doc });
export const appQuit = () => invoke<void>("app_quit");
export const settingsExport = (name: string, json: string) => invoke<boolean>("settings_export", { name, json });
export const markdownExport = (name: string, text: string) => invoke<boolean>("settings_export", { name, json: text, ext: "md" });

export const onDirty = (cb: (d: { doc: number; dirty: boolean }) => void) => listenAs(Dirty, "doc:dirty", cb);
export const onConflict = (cb: (doc: number) => void) => listenAs(DocFlag, "doc:conflict", (d) => cb(d.doc));
export const onFocusDoc = (cb: (doc: number) => void) => listenAs(DocFlag, "doc:focus", (d) => cb(d.doc));
export const onCloseRequested = (cb: () => void) => listenHere<unknown>("app:close_requested", () => cb());
export const onDoc = (event: "doc:opened" | "doc:reloaded", cb: (d: DocInfo) => void) => listenAs(DocInfo, event, cb);
export const onReloadFailed = (cb: (d: ReloadFailed) => void) => listenAs(ReloadFailed, "doc:reload_failed", cb);
export const onPasswordRequired = (cb: (d: z.infer<typeof PasswordRequired>) => void) => listenAs(PasswordRequired, "doc:password_required", cb);
export const onOpenFailed = (cb: (d: z.infer<typeof OpenFailed>) => void) => listenAs(OpenFailed, "doc:open_failed", cb);

const tileBase = navigator.userAgent.includes("Windows") ? "http://owl.localhost" : "owl://localhost";

async function fetchBitmap(path: string): Promise<ImageData | null> {
  const res = await fetch(`${tileBase}/${path}`);
  if (!res.ok) return null;
  const buf = await res.arrayBuffer();
  if (buf.byteLength < 8) return null;
  const [w, h] = new Uint32Array(buf, 0, 2);
  if (!w || !h || buf.byteLength - 8 !== w * h * 4) return null;
  return new ImageData(new Uint8ClampedArray(buf, 8), w, h);
}

export function fetchTile(doc: number, rev: number, page: number, scale: number, x: number, y: number, annotations = true): Promise<ImageData | null> {
  return fetchBitmap(`tile/${doc}/${rev}/${page}/${scale}/${x}/${y}${annotations ? "" : "/plain"}`);
}

export function fetchPage(doc: number, rev: number, page: number, scale: number, annotations = true): Promise<ImageData | null> {
  return fetchBitmap(`page/${doc}/${rev}/${page}/${scale}${annotations ? "" : "/plain"}`);
}
