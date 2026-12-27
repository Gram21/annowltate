import { useEffect, useRef } from "react";
import { useShallow } from "zustand/react/shallow";
import { format, translate, type Key } from "../model/i18n";
import { activeProfile, bindingsOf } from "../model/profiles";
import { commandFor, isMac } from "../model/shortcuts";
import { windowTitle } from "../model/tabs";
import { edgeStep, pageAtScroll, rows } from "../model/views";
import { scrollAfterZoom, zoomIn, zoomOut } from "../model/zoom";
import { checkForUpdates, initLanguage, run, setTitle, subscribeDocs, subscribeMenu, useStore } from "../state/store";
import { About } from "./About";
import { Banners } from "./Banners";
import { EmptyView } from "./EmptyView";
import { GroupDialog } from "./GroupDialog";
import { MenuBar } from "./MenuBar";
import { Meta } from "./Meta";
import { Minimap } from "./Minimap";
import { OcrComponents } from "./OcrComponents";
import { Page } from "./Page";
import { Pdfa } from "./Pdfa";
import { Presentation } from "./Presentation";
import { Print } from "./Print";
import { Ribbon } from "./Ribbon";
import { Settings } from "./Settings";
import { Sidebar } from "./Sidebar";
import { SignAdd } from "./Signatures";
import { TabBar } from "./TabBar";
import { Unlock } from "./Unlock";
import { useNearPages } from "./useNearPages";
import { Xmp } from "./Xmp";

export function App() {
  const { active, docs, locale, theme, invertPages, settings, mode, current, sidebar, openFromGrid, setCurrent, goPage, presentation } = useStore(
    useShallow((s) => ({
      active: s.active,
      docs: s.docs,
      locale: s.locale,
      theme: s.theme,
      invertPages: s.invertPages,
      settings: s.settings,
      mode: s.mode,
      current: s.current,
      sidebar: s.sidebar,
      openFromGrid: s.openFromGrid,
      setCurrent: s.setCurrent,
      goPage: s.goPage,
      presentation: s.presentation,
    })),
  );
  const activeTitle = useStore((s) => s.tabs.find((x) => x.id === s.active)?.title);
  const activeDirty = useStore((s) => s.active !== null && !!s.dirty[s.active]);
  const t = (k: Key) => translate(locale, k);
  const mac = isMac();
  const view = useRef<HTMLElement>(null);

  useEffect(subscribeDocs, []);
  useEffect(subscribeMenu, []);
  useEffect(() => void checkForUpdates(false), []);
  useEffect(() => {
    void initLanguage().catch(() => undefined);
  }, []);
  useEffect(() => {
    const root = document.documentElement;
    if (theme === "system") root.removeAttribute("data-theme");
    else root.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);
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
  }, [mac]);

  useEffect(() => {
    const onWheel = (e: WheelEvent) => {
      const el = view.current;
      if (!(e.ctrlKey || e.metaKey) || !el?.contains(e.target as Node)) return;
      e.preventDefault();
      const { zoom: from, setZoom } = useStore.getState();
      setZoom((e.deltaY < 0 ? zoomIn : zoomOut)(from));
      const to = useStore.getState().zoom;
      const box = el.getBoundingClientRect();
      const [x, y] = [e.clientX - box.left, e.clientY - box.top];
      requestAnimationFrame(() => {
        el.scrollLeft = scrollAfterZoom(el.scrollLeft, x, from, to);
        el.scrollTop = scrollAfterZoom(el.scrollTop, y, from, to);
      });
    };
    window.addEventListener("wheel", onWheel, { passive: false });
    return () => window.removeEventListener("wheel", onWheel);
  }, []);

  const doc = active === null ? undefined : docs[active];
  const count = doc?.pages.length ?? 0;
  const near = useNearPages(view, `${doc?.id}-${count}-${mode}-${settings.coverPage}`);
  const edge = useRef<"top" | "bottom" | null>(null);

  useEffect(() => {
    if (mode !== "single" || !view.current) return;
    view.current.scrollTop = edge.current === "bottom" ? view.current.scrollHeight : 0;
    edge.current = null;
  }, [current, mode]);

  useEffect(() => {
    const top = doc && useStore.getState().scroll[doc.id];
    if (top !== undefined && view.current) view.current.scrollTop = top;
  }, [doc?.id, doc?.rev]);

  const onScroll = (e: React.UIEvent<HTMLElement>) => {
    if (mode === "grid" || !doc) return;
    useStore.getState().setScroll(doc.id, e.currentTarget.scrollTop);
    if (mode === "single") return;
    const viewTop = e.currentTarget.getBoundingClientRect().top + 40;
    const tops = Array.from({ length: count }, (_, i) => document.getElementById(`page-${i}`)?.getBoundingClientRect().top ?? Infinity);
    const best = pageAtScroll(tops, viewTop);
    if (best !== current) setCurrent(best);
  };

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
      <Ribbon />
      <TabBar />
      <Banners />
      <div className="body">
        {doc && sidebar && <Sidebar doc={doc} />}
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
                  const page = (
                    <Page
                      key={`${doc.id}-${i}`}
                      doc={doc.id}
                      rev={doc.rev}
                      page={i}
                      width={p.width}
                      height={p.height}
                      zoom={mode === "grid" ? 0.25 : undefined}
                      active={near === null || near.has(i) || i === current}
                    />
                  );
                  return mode === "grid" ? (
                    <button key={i} className="thumb" aria-label={format(locale, "page.thumb", i + 1)} onClick={() => openFromGrid(i)}>
                      {page}
                    </button>
                  ) : (
                    page
                  );
                })}
              </div>
            ))
          ) : (
            <EmptyView />
          )}
        </main>
        {doc && settings.minimap && mode === "continuous" && !presentation && <Minimap doc={doc} view={view} />}
      </div>
    </div>
  );
}
