import { scrollAfterZoom, zoomIn, zoomOut } from "../model/zoom";
import { useEffect, useRef, useState } from "react";
import { commands, defaultToolbar, needsDoc, ribbonStep, ribbonTabs } from "../model/commands";
import { commandFor, isMac, shortcutLabels } from "../model/shortcuts";
import { activeProfile, bindingsOf } from "../model/profiles";
import { formatNumber, translate, type Key } from "../model/i18n";
import { allPages, keepEdits, reloadFromDisk, cancelOcr, applyPageAsk, runOcr, openComponents, cancelRedact, confirmRedact, closeDoc, flattenForm, initLanguage, setRedactSanitize, setRedactFill, loadRecent, openRecent, run, setTitle, subscribeDocs, subscribeMenu, useStore, checkForUpdates, restoreLastSession } from "../state/store";
import { edgeStep, rows } from "../model/views";
import { pageText, resolvePage } from "../model/labels";
import { noticeKey } from "../model/synctex";
import { openReasonKey } from "../model/open";
import { FindBar } from "./FindBar";
import { Minimap } from "./Minimap";
import { Outline } from "./Outline";
import { useRevealCurrent } from "./useRevealCurrent";
import { useNearPages } from "./useNearPages";
import { Annotations } from "./Annotations";
import { Page } from "./Page";
import { SignPanel, SignAdd } from "./Signatures";
import { StylePanel } from "./StylePanel";
import { Meta } from "./Meta";
import { Xmp } from "./Xmp";
import { About } from "./About";
import { windowTitle } from "../model/tabs";
import { Unlock } from "./Unlock";
import { Pdfa } from "./Pdfa";
import { RedactReview } from "./Redact";
import { Print } from "./Print";
import { Settings } from "./Settings";
import { Icon } from "./icons";
import { TabBar } from "./TabBar";
import { MenuBar } from "./MenuBar";
import { UpdateBanner } from "./UpdateBanner";
import { GroupDialog } from "./GroupDialog";
import { OcrComponents } from "./OcrComponents";
import { Tip } from "./Tooltip";
import { ViewModeMenu } from "./ViewModeMenu";
import { Presentation } from "./Presentation";


export function App() {
  const { tool, active, docs, locale, zoom, stale, conflict, liveOff, theme, invertPages, settings, mode, current, sidebar, panel, findOpen, signNotice, signed, ocr, ocrAsk, synctexNotice, openError, placeholders, relocate, openFromGrid, setCurrent, goPage, jumpTo, picked, pickPage, dropPages, ribbon, ribbonHidden, flattenAsk, pageAsk, redactAsk, redactNotice, redactError, docError, presentation, sessionAsk } = useStore();
  const t = (k: Key) => translate(locale, k);
  const mac = isMac();
  const shortcuts = (id: string) => shortcutLabels(activeProfile(settings), id, mac);
  const setRibbon = (p: { ribbon?: string; ribbonHidden?: boolean }) => {
    useStore.setState(p);
    if (p.ribbonHidden !== undefined) localStorage.setItem("ribbonHidden", p.ribbonHidden ? "1" : "0");
  };
  const ribbonGroups = (id: string) => activeProfile(settings).ribbon?.[id] ?? ribbonTabs.find((r) => r.id === id)?.groups ?? [];

  useEffect(subscribeDocs, []);
  useEffect(subscribeMenu, []);
  useEffect(() => void checkForUpdates(false), []);
  useEffect(() => {
    void initLanguage().catch(() => undefined);
  }, []);
  const [recent, setRecent] = useState<string[]>([]);
  useEffect(() => {
    if (active === null) void loadRecent().then(setRecent).catch(() => setRecent([]));
  }, [active]);
  useEffect(() => {
    const root = document.documentElement;
    if (theme === "system") root.removeAttribute("data-theme");
    else root.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);
  const activeTitle = useStore((s) => s.tabs.find((x) => x.id === s.active)?.title);
  const activeDirty = useStore((s) => s.active !== null && !!s.dirty[s.active]);
  useEffect(() => {
    setTitle(windowTitle(activeTitle, activeDirty));
  }, [activeTitle, activeDirty]);
  useEffect(() => {
    document.documentElement.toggleAttribute("data-invert", invertPages);
  }, [invertPages]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const cmd = commandFor(e, mac, bindingsOf(activeProfile(useStore.getState().settings)));
      if (!cmd) return;
      e.preventDefault();
      run(cmd);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => {
    const onWheel = (e: WheelEvent) => {
      const view = document.querySelector<HTMLElement>("main.view");
      if (!(e.ctrlKey || e.metaKey) || !view?.contains(e.target as Node)) return;
      e.preventDefault();
      const { zoom: from, setZoom } = useStore.getState();
      setZoom((e.deltaY < 0 ? zoomIn : zoomOut)(from));
      const to = useStore.getState().zoom;
      const box = view.getBoundingClientRect();
      const [x, y] = [e.clientX - box.left, e.clientY - box.top];
      requestAnimationFrame(() => {
        view.scrollLeft = scrollAfterZoom(view.scrollLeft, x, from, to);
        view.scrollTop = scrollAfterZoom(view.scrollTop, y, from, to);
      });
    };
    window.addEventListener("wheel", onWheel, { passive: false });
    return () => window.removeEventListener("wheel", onWheel);
  }, []);

  const doc = active === null ? undefined : docs[active];
  const count = doc?.pages.length ?? 0;
  const [draft, setDraft] = useState<string | null>(null);
  const view = useRef<HTMLElement>(null);
  const sidebarEl = useRef<HTMLElement>(null);
  useRevealCurrent(sidebarEl, panel === "thumbs" && doc ? current : null);
  const near = useNearPages(view, `${doc?.id}-${count}-${mode}-${settings.coverPage}`);
  const nearThumbs = useNearPages(sidebarEl, `${doc?.id}-${count}-${sidebar}-${panel}`);
  const edge = useRef<"top" | "bottom" | null>(null);
  useEffect(() => {
    if (mode !== "single" || !view.current) return;
    view.current.scrollTop = edge.current === "bottom" ? view.current.scrollHeight : 0;
    edge.current = null;
  }, [current, mode]);

  useEffect(() => {
    const top = doc && useStore.getState().scroll[doc.id];
    if (top !== undefined && view.current) view.current.scrollTop = top;
  }, [doc?.rev]);

  const onScroll = (e: React.UIEvent<HTMLElement>) => {
    if (mode === "grid" || !doc) return;
    useStore.getState().setScroll(doc.id, e.currentTarget.scrollTop);
    const top = e.currentTarget.getBoundingClientRect().top + 40;
    const below = (i: number) => (document.getElementById(`page-${i}`)?.getBoundingClientRect().bottom ?? -Infinity) > top;
    let lo = 0;
    let hi = count - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (below(mid)) hi = mid;
      else lo = mid + 1;
    }
    const best = count > 0 && below(lo) ? lo : 0;
    if (best !== current) setCurrent(best);
  };

  const widget = (id: string) =>
    id === "@page" ? (
      <span key={id} className="pager">
        <input
          aria-label={t("page.number")}
          disabled={!doc}
          value={draft ?? (doc ? pageText(doc.labels ?? [], current) : "")}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => setDraft(null)}
          onKeyDown={(e) => {
            if (e.key !== "Enter") return;
            const n = doc ? resolvePage(draft ?? "", doc.labels ?? [], count) : undefined;
            if (n !== undefined) jumpTo(n);
            setDraft(null);
            e.currentTarget.blur();
          }}
        />
        <span className="total">/ {count || "–"}</span>
      </span>
    ) : (
      <span key={id} className="zoom">{formatNumber(locale, Math.round(zoom * 100))}%</span>
    );
  // REQ-VIW-213
  return (
    <div className={presentation ? "app presenting" : "app"}>
      <h1 className="sr-only">{t("app.name")}</h1>
      <Print />
      <Presentation />
      <Meta />
      <Xmp />
      <About />
      <Unlock />
      <Pdfa />
      <Settings />
      <GroupDialog />
      <OcrComponents />
      <SignAdd />
      <MenuBar />
      <header className="toolbar" aria-label={t("toolbar.main")}>
        {activeProfile(settings).toolbar.map((group, g) => (
          <div key={g} className="group">
            {group.map((id) => (id === "viewMode" ? <ViewModeMenu key={id} disabled={!doc} shortcuts={shortcuts(id)} /> : id.startsWith("@") ? widget(id) : (
                <Tip key={id} label={t(id === "theme" ? `cmd.theme.${theme}` : commands[id]!.label)} shortcuts={shortcuts(id)}>
                  <button className="icon" aria-pressed={commands[id]!.icon && (tool === id || (id === "select" && tool === null)) ? true : undefined} aria-label={t(id === "theme" ? `cmd.theme.${theme}` : commands[id]!.label)} disabled={needsDoc(id) && !doc} onClick={() => run(id)}>
                    <Icon name={id === "theme" ? `theme.${theme}` : commands[id]!.icon ?? "plus"} />
                  </button>
                </Tip>
              )))}
          </div>
        ))}
      </header>
      <nav
        className="ribbon-tabs"
        role="tablist"
        aria-label={t("ribbon.list")}
        onKeyDown={(e) => {
          const next = ribbonStep(ribbon, e.key);
          if (!next) return;
          e.preventDefault();
          useStore.setState({ ribbon: next });
          document.getElementById(`ribbon-${next}`)?.focus();
        }}
      >
        {ribbonTabs.map((r) => (
          <button key={r.id} id={`ribbon-${r.id}`} role="tab" aria-selected={ribbon === r.id} aria-controls="ribbon-panel" tabIndex={ribbon === r.id ? 0 : -1} onClick={() => setRibbon({ ribbon: r.id, ribbonHidden: false })}>{t(r.label as Key)}</button>
        ))}
        <button className="ribbon-toggle" aria-expanded={!ribbonHidden} aria-controls="ribbon-panel" onClick={() => setRibbon({ ribbonHidden: !ribbonHidden })}>{t(ribbonHidden ? "ribbon.show" : "ribbon.hide")}</button>
      </nav>
      <div id="ribbon-panel" className="toolbar ribbon" hidden={ribbonHidden} role="tabpanel" aria-labelledby={`ribbon-${ribbon}`}>
        {ribbonGroups(ribbon).map((group, g) => (
          <div key={g} className="group">
            {group.map((id) => (
                <Tip key={id} label={t(id === "theme" ? `cmd.theme.${theme}` : commands[id]!.label)} shortcuts={shortcuts(id)}>
                  <button className="icon" aria-pressed={commands[id]!.icon && (tool === id || (id === "select" && tool === null)) ? true : undefined} aria-label={t(id === "theme" ? `cmd.theme.${theme}` : commands[id]!.label)} disabled={needsDoc(id) && !doc} onClick={() => run(id)}>
                    <Icon name={id === "theme" ? `theme.${theme}` : commands[id]!.icon ?? "plus"} />
                  </button>
                </Tip>
              ))}
          </div>
        ))}
        {ribbon === "sign" && <SignPanel />}
        {ribbon === "annotate" && <StylePanel />}
        {ribbon === "forms" && !ribbonGroups(ribbon).length && <span className="soon">{t("ribbon.formsHint")}</span>}
        {redactAsk && redactAsk.doc === active && (
          <>
            <span className="soon">{t("redact.confirm")}</span>
            {signed[redactAsk.doc] && <span className="soon" role="alert">{t("redact.signed")}</span>}
            <label><input type="checkbox" checked={redactAsk.sanitize} onChange={(e) => setRedactSanitize(e.target.checked)} />{t("redact.sanitize")}</label>
            <label>{t("redact.fill")} <input type="color" value={settings.redactFill} onChange={(e) => setRedactFill(e.target.value)} /></label>
            <button onClick={() => void confirmRedact()}>{t("redact.apply")}</button>
            <button onClick={cancelRedact}>{t("unsaved.cancel")}</button>
          </>
        )}
        {pageAsk && (
          <form onSubmit={(e) => { e.preventDefault(); applyPageAsk(Number(new FormData(e.currentTarget).get("value"))); }}>
            <span className="soon">{t(commands[pageAsk]!.label)}</span>
            <input name="value" type="number" min={1} autoFocus aria-label={t("pageAsk.value")} />
            <button type="submit">{t("pageAsk.apply")}</button>
            <button type="button" onClick={() => useStore.setState({ pageAsk: null })}>{t("unsaved.cancel")}</button>
          </form>
        )}
        {ribbon === "forms" && flattenAsk !== null && flattenAsk === active && (
          <>
            <span className="soon">{t("flatten.confirm")}</span>
            <button onClick={() => flattenForm(flattenAsk)}>{t("flatten.apply")}</button>
            <button onClick={() => useStore.setState({ flattenAsk: null })}>{t("unsaved.cancel")}</button>
          </>
        )}
      </div>
      <TabBar />
      <UpdateBanner />
      {doc && findOpen && <FindBar placeholder={t("find.placeholder")} />}
      {doc && <RedactReview doc={doc.id} t={t} />}
      {doc && signed[doc.id] && <div className="banner" role="alert">{t("sign.signedDoc")}</div>}
      {doc?.xfa && <div className="banner" role="status">{t("xfa.notice")}</div>}
      {ocrAsk && ocrAsk.doc === active && (
        <div className="banner" role="group" aria-label={t("ocr.options")}>
          {ocrAsk.available.map((l) => (
            <label key={l}>
              <input type="checkbox" checked={ocrAsk.langs.includes(l)} onChange={(e) => useStore.setState({ ocrAsk: { ...ocrAsk, langs: e.target.checked ? [...ocrAsk.langs, l] : ocrAsk.langs.filter((x) => x !== l) } })} />
              {l}
            </label>
          ))}
          <label>
            <input type="checkbox" checked={ocrAsk.force} onChange={(e) => useStore.setState({ ocrAsk: { ...ocrAsk, force: e.target.checked } })} />
            {t("ocr.force")}
          </label>
          <button disabled={ocrAsk.langs.length === 0} onClick={() => runOcr(ocrAsk.doc, allPages(doc?.pages.length ?? 0), ocrAsk.langs, ocrAsk.force)}>{t("ocr.all")}</button>
          {picked.pages.length > 0 && <button disabled={ocrAsk.langs.length === 0} onClick={() => runOcr(ocrAsk.doc, [...picked.pages].sort((a, b) => a - b), ocrAsk.langs, ocrAsk.force)}>{t("ocr.selected")}</button>}
          {ocrAsk.available.length === 0 && <button onClick={() => openComponents()}>{t("ocr.components.open")}</button>}
          <button onClick={() => useStore.setState({ ocrAsk: null })}>{t("unsaved.cancel")}</button>
        </div>
      )}
      {sessionAsk && (
        <div className="banner" role="status">
          {t("session.ask")}
          <button onClick={() => void restoreLastSession()}>{t("session.askRestore")}</button>
          <button onClick={() => useStore.setState({ sessionAsk: false })}>{t("unsaved.cancel")}</button>
        </div>
      )}
      {ocr && <div className="banner" role="status">{t("ocr.running")} {ocr.done}/{ocr.total}<button onClick={cancelOcr}>{t("ocr.cancel")}</button></div>}
      {redactNotice !== null && <div className="banner" role="status">{t("redact.raster").replace("{}", redactNotice.map((p) => p + 1).join(", "))}<Tip label={t("banner.dismiss")}><button aria-label={t("banner.dismiss")} onClick={() => useStore.setState({ redactNotice: null })}>×</button></Tip></div>}
      {redactError && <div className="banner" role="alert">{t(redactError.key)} {redactError.detail}<Tip label={t("banner.dismiss")}><button aria-label={t("banner.dismiss")} onClick={() => useStore.setState({ redactError: null })}>×</button></Tip></div>}
      {docError && <div className="banner" role="alert">{t(docError.key)} {docError.detail}<Tip label={t("banner.dismiss")}><button aria-label={t("banner.dismiss")} onClick={() => useStore.setState({ docError: null })}>×</button></Tip></div>}
      {doc && signNotice && <div className="banner" role="status">{t("sign.notice")}<Tip label={t("banner.dismiss")}><button aria-label={t("banner.dismiss")} onClick={() => useStore.setState({ signNotice: false })}>×</button></Tip></div>}
      {synctexNotice && <div className="banner" role="status">{t(noticeKey(synctexNotice.code))} {synctexNotice.detail}<Tip label={t("banner.dismiss")}><button aria-label={t("banner.dismiss")} onClick={() => useStore.setState({ synctexNotice: null })}>×</button></Tip></div>}
      {openError && <div className="banner" role="alert">{t("open.failed").replace("{}", openError.name)} {t(openReasonKey(openError.code))}<Tip label={t("banner.dismiss")}><button aria-label={t("banner.dismiss")} onClick={() => useStore.setState({ openError: null })}>×</button></Tip></div>}
      {doc && conflict[doc.id] && (
        <div className="banner" role="alert">
          {t("error.conflict")}
          <button onClick={() => void reloadFromDisk(doc.id)}>{t("conflict.reload")}</button>
          <button onClick={() => run("saveAs")}>{t("conflict.saveAs")}</button>
          <button onClick={() => keepEdits(doc.id)}>{t("conflict.keep")}</button>
        </div>
      )}
      {doc && liveOff[doc.id] && <div className="banner" role="status">{t("live.off")}<button onClick={() => run("liveReload")}>{t("live.turnOn")}</button></div>}
      {doc && stale[doc.id] && <div className="banner" role="status">{t("error.reload")}</div>}
      <div className="body">
        {doc && sidebar && (
          <aside ref={sidebarEl} className={panel === "thumbs" ? "sidebar" : "sidebar outline-panel"} aria-label={t(panel === "thumbs" ? "panel.thumbs" : panel === "outline" ? "cmd.outline" : "cmd.annotations")}>
            <div className="sidebar-head">
              <div role="tablist" aria-label={t("sidebar.panels")}>
                {([["thumbs", "view.grid", "panel.thumbs"], ["outline", "outline", "cmd.outline"], ["annotations", "annotations", "cmd.annotations"]] as const).map(([id, icon, label]) => (
                  <button key={id} type="button" role="tab" className="sidebar-tab" aria-selected={panel === id} aria-label={t(label)} title={t(label)} onClick={() => useStore.setState({ panel: id })}><Icon name={icon} size={16} /></button>
                ))}
              </div>
              <button type="button" className="dialog-close" aria-label={t("sidebar.close")} title={t("sidebar.close")} onClick={() => run("sidebar")}><Icon name="close" size={16} /></button>
            </div>
            {panel === "outline" ? <Outline doc={doc.id} rev={doc.rev} empty={t("outline.none")} /> : panel === "annotations" ? <Annotations doc={doc.id} rev={doc.rev} t={t} /> : (
              <>
                {doc.pages.map((p, i) => (
                  <button
                    key={`${doc.id}-${i}`}
                    className={picked.pages.includes(i) ? "thumb sel" : i === current ? "thumb cur" : "thumb"}
                    aria-pressed={picked.pages.includes(i)}
                    aria-current={i === current ? "page" : undefined}
                    draggable
                    onClick={(e) => { pickPage(i, { toggle: e.metaKey || e.ctrlKey, range: e.shiftKey }); goPage(i); }}
                    onDragStart={(e) => { if (!picked.pages.includes(i)) pickPage(i, { toggle: false, range: false }); e.dataTransfer.effectAllowed = "move"; }}
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={(e) => { e.preventDefault(); dropPages(i); }}
                  >
                    <Page doc={doc.id} rev={doc.rev} page={i} width={p.width} height={p.height} zoom={120 / p.width} active={nearThumbs === null || nearThumbs.has(i) || i === current} />
                    <span>{i + 1}</span>
                  </button>
                ))}
              </>
            )}
          </aside>
        )}
        <main
          ref={view}
          className="view"
          aria-label={t("view.document")}
          onScroll={onScroll}
          onWheel={(e) => {
            if (mode !== "single" || !doc || presentation) return;
            const el = e.currentTarget;
            const step = edgeStep(e.deltaY, el.scrollTop <= 0, el.scrollTop + el.clientHeight >= el.scrollHeight - 1, current, count);
            if (!step) return;
            edge.current = step.edge;
            goPage(step.page);
          }}
        >
          {doc ? (
            rows(mode, count, current, settings.coverPage).map((row, r) => (
              <div key={r} className={mode === "grid" ? "grid" : "row"}>
                {row.map((i) => {
                  const p = doc.pages[i]!;
                  const page = <Page key={`${doc.id}-${i}`} doc={doc.id} rev={doc.rev} page={i} width={p.width} height={p.height} zoom={mode === "grid" ? 0.25 : undefined} active={near === null || near.has(i) || i === current} />;
                  return mode === "grid" ? (
                    <button key={i} className="thumb" aria-label={t("page.thumb").replace("{}", String(i + 1))} onClick={() => openFromGrid(i)}>{page}</button>
                  ) : (
                    page
                  );
                })}
              </div>
            ))
          ) : active !== null && placeholders[active] ? (
            <div className="empty placeholder" role="status">
              {placeholders[active]!.missing ? (
                <>
                  <p>{t("tab.missing")}</p>
                  <p className="path">{placeholders[active]!.path}</p>
                  <button className="primary" onClick={() => relocate(active)}>{t("tab.relocate")}</button>
                  <button onClick={() => void closeDoc(active)}>{t("tab.close")}</button>
                </>
              ) : (
                <p>{t("tab.loading")}</p>
              )}
            </div>
          ) : (
            <div className="empty">
              <img src="/logo-mark.svg" alt="" width="96" height="96" />
              <p>{t("empty.hint")}</p>
              <button className="primary" onClick={() => run("open")}>{t("empty.open")}</button>
              {recent.length > 0 && (
                <ul className="recent">
                  {recent.map((name, i) => (
                    <li key={i}><button onClick={() => void openRecent(i)}>{name}</button></li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </main>
        {doc && settings.minimap && mode === "continuous" && !presentation && <Minimap doc={doc} view={view} />}
      </div>
    </div>
  );
}
