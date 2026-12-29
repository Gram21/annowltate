import { useShallow } from "zustand/react/shallow";
import { format, translate, type Key } from "../model/i18n";
import { parseNoteBlocks, parseNoteInline } from "../model/releaseNotes";
import { closeUpdateDetails, dismissUpdate, installUpdate, loadUpdateReleaseNotes, skipUpdate, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { useDialog } from "./useDialog";
import pkg from "../../package.json";

function InlineText({ text }: { text: string }) {
  return (
    <>
      {parseNoteInline(text).map((part, i) =>
        part.kind === "code" ? <code key={i}>{part.text}</code> : <span key={i}>{part.text}</span>,
      )}
    </>
  );
}

export function UpdateDialog() {
  const { open, update, locale } = useStore(
    useShallow((s) => ({
      open: s.updateDetailsOpen && s.update.phase === "available",
      update: s.update,
      locale: s.locale,
    })),
  );
  const root = useDialog(open, closeUpdateDetails);
  if (!open) return null;
  const t = (k: Key) => translate(locale, k);
  const title = format(locale, "update.detailsTitle", { version: update.version });
  const from = update.currentVersion || pkg.version;

  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={title}>
      <div className="update-dialog">
        <DialogHeader title={title} onClose={closeUpdateDetails} />
        <p className="hint">{format(locale, "update.versionRange", { from, to: update.version })}</p>
        <div className="update-notes">
          {update.notesStatus === "loading" && <p role="status">{t("update.loadingNotes")}</p>}
          {update.notesStatus === "error" && (
            <div className="update-notes-error" role="alert">
              <p>{t("update.notesError")}</p>
              <button type="button" onClick={() => void loadUpdateReleaseNotes(true)}>{t("update.retry")}</button>
            </div>
          )}
          {update.notesStatus === "loaded" && update.releaseNotes.length === 0 && <p>{t("update.noNotes")}</p>}
          {update.releaseNotes.map((entry) => {
            const blocks = parseNoteBlocks(entry.body);
            return (
              <section key={entry.version} className="release-entry">
                <h3 className="release-heading">
                  <span>v{entry.version}</span>
                  {entry.date && <span className="release-date">{entry.date}</span>}
                </h3>
                {blocks.length === 0 ? (
                  <p className="hint">{t("update.noNotes")}</p>
                ) : (
                  blocks.map((block, idx) => {
                    if (block.kind === "heading") {
                      return <h4 key={idx}><InlineText text={block.text} /></h4>;
                    }
                    if (block.kind === "list") {
                      return (
                        <ul key={idx}>
                          {block.items.map((item, j) => (
                            <li key={j}><InlineText text={item} /></li>
                          ))}
                        </ul>
                      );
                    }
                    return <p key={idx}><InlineText text={block.text} /></p>;
                  })
                )}
              </section>
            );
          })}
        </div>
        <div className="actions update-actions">
          <button type="button" className="update-skip" onClick={skipUpdate}>{t("update.skip")}</button>
          <button type="button" onClick={dismissUpdate}>{t("update.later")}</button>
          <button type="button" className="primary" onClick={() => void installUpdate()}>{t("update.install")}</button>
        </div>
      </div>
    </div>
  );
}
