import type { ReactNode } from "react";
import { useShallow } from "zustand/react/shallow";
import { format, translate, type Key } from "../model/i18n";
import { openReasonKey } from "../model/open";
import { noticeKey } from "../model/synctex";
import { allPages, cancelOcr, keepEdits, openComponents, reloadFromDisk, restoreLastSession, run, runOcr, useStore } from "../state/store";
import { FindBar } from "./FindBar";
import { RedactReview } from "./Redact";
import { Tip } from "./Tooltip";
import { UpdateBanner } from "./UpdateBanner";

function Banner({ role, onDismiss, dismissLabel, children }: { role: "status" | "alert"; onDismiss?: () => void; dismissLabel?: string; children: ReactNode }) {
  return (
    <div className="banner" role={role}>
      {children}
      {onDismiss && dismissLabel && (
        <Tip label={dismissLabel}>
          <button aria-label={dismissLabel} onClick={onDismiss}>×</button>
        </Tip>
      )}
    </div>
  );
}

export function Banners() {
  const { active, docs, locale, stale, conflict, liveOff, findOpen, signNotice, signed, ocr, ocrAsk, synctexNotice, openError, picked, redactNotice, redactError, docError, sessionAsk } = useStore(
    useShallow((s) => ({
      active: s.active,
      docs: s.docs,
      locale: s.locale,
      stale: s.stale,
      conflict: s.conflict,
      liveOff: s.liveOff,
      findOpen: s.findOpen,
      signNotice: s.signNotice,
      signed: s.signed,
      ocr: s.ocr,
      ocrAsk: s.ocrAsk,
      synctexNotice: s.synctexNotice,
      openError: s.openError,
      picked: s.picked,
      redactNotice: s.redactNotice,
      redactError: s.redactError,
      docError: s.docError,
      sessionAsk: s.sessionAsk,
    })),
  );
  const t = (k: Key) => translate(locale, k);
  const dismiss = t("banner.dismiss");
  const doc = active === null ? undefined : docs[active];

  return (
    <>
      <UpdateBanner />
      {doc && findOpen && <FindBar placeholder={t("find.placeholder")} />}
      {doc && <RedactReview doc={doc.id} t={t} />}
      {doc && signed[doc.id] && <Banner role="alert">{t("sign.signedDoc")}</Banner>}
      {doc?.xfa && <Banner role="status">{t("xfa.notice")}</Banner>}
      {ocrAsk && ocrAsk.doc === active && (
        <div className="banner" role="group" aria-label={t("ocr.options")}>
          {ocrAsk.available.map((l) => (
            <label key={l}>
              <input
                type="checkbox"
                checked={ocrAsk.langs.includes(l)}
                onChange={(e) => useStore.setState({ ocrAsk: { ...ocrAsk, langs: e.target.checked ? [...ocrAsk.langs, l] : ocrAsk.langs.filter((x) => x !== l) } })}
              />
              {l}
            </label>
          ))}
          <label>
            <input type="checkbox" checked={ocrAsk.force} onChange={(e) => useStore.setState({ ocrAsk: { ...ocrAsk, force: e.target.checked } })} />
            {t("ocr.force")}
          </label>
          <button disabled={ocrAsk.langs.length === 0} onClick={() => runOcr(ocrAsk.doc, allPages(doc?.pages.length ?? 0), ocrAsk.langs, ocrAsk.force)}>{t("ocr.all")}</button>
          {picked.pages.length > 0 && (
            <button disabled={ocrAsk.langs.length === 0} onClick={() => runOcr(ocrAsk.doc, [...picked.pages].sort((a, b) => a - b), ocrAsk.langs, ocrAsk.force)}>
              {t("ocr.selected")}
            </button>
          )}
          {ocrAsk.available.length === 0 && <button onClick={() => openComponents()}>{t("ocr.components.open")}</button>}
          <button onClick={() => useStore.setState({ ocrAsk: null })}>{t("unsaved.cancel")}</button>
        </div>
      )}
      {sessionAsk && (
        <Banner role="status">
          {t("session.ask")}
          <button onClick={() => void restoreLastSession()}>{t("session.askRestore")}</button>
          <button onClick={() => useStore.setState({ sessionAsk: false })}>{t("unsaved.cancel")}</button>
        </Banner>
      )}
      {ocr && (
        <Banner role="status">
          {t("ocr.running")} {ocr.done}/{ocr.total}
          <button onClick={cancelOcr}>{t("ocr.cancel")}</button>
        </Banner>
      )}
      {redactNotice !== null && (
        <Banner role="status" dismissLabel={dismiss} onDismiss={() => useStore.setState({ redactNotice: null })}>
          {format(locale, "redact.raster", redactNotice.map((p) => p + 1).join(", "))}
        </Banner>
      )}
      {redactError && (
        <Banner role="alert" dismissLabel={dismiss} onDismiss={() => useStore.setState({ redactError: null })}>
          {t(redactError.key)} {redactError.detail}
        </Banner>
      )}
      {docError && (
        <Banner role="alert" dismissLabel={dismiss} onDismiss={() => useStore.setState({ docError: null })}>
          {t(docError.key)} {docError.detail}
        </Banner>
      )}
      {doc && signNotice && (
        <Banner role="status" dismissLabel={dismiss} onDismiss={() => useStore.setState({ signNotice: false })}>
          {t("sign.notice")}
        </Banner>
      )}
      {synctexNotice && (
        <Banner role="status" dismissLabel={dismiss} onDismiss={() => useStore.setState({ synctexNotice: null })}>
          {t(noticeKey(synctexNotice.code))} {synctexNotice.detail}
        </Banner>
      )}
      {openError && (
        <Banner role="alert" dismissLabel={dismiss} onDismiss={() => useStore.setState({ openError: null })}>
          {format(locale, "open.failed", openError.name)} {t(openReasonKey(openError.code))}
        </Banner>
      )}
      {doc && conflict[doc.id] && (
        <Banner role="alert">
          {t("error.conflict")}
          <button onClick={() => void reloadFromDisk(doc.id)}>{t("conflict.reload")}</button>
          <button onClick={() => run("saveAs")}>{t("conflict.saveAs")}</button>
          <button onClick={() => keepEdits(doc.id)}>{t("conflict.keep")}</button>
        </Banner>
      )}
      {doc && liveOff[doc.id] && (
        <Banner role="status">
          {t("live.off")}
          <button onClick={() => run("liveReload")}>{t("live.turnOn")}</button>
        </Banner>
      )}
      {doc && stale[doc.id] && <Banner role="status">{t("error.reload")}</Banner>}
    </>
  );
}
