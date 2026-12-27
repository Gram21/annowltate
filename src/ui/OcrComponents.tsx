import { useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { format, translate, type Key } from "../model/i18n";
import { allComponents, componentErrorKey, defaultSelection, downloadBytes, formatMegabytes, languageKey, missingIds, type OcrStatus } from "../model/ocrComponents";
import { cancelComponents, closeComponents, installComponents, removeComponents, useStore } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { Tip } from "./Tooltip";
import { useDialog } from "./useDialog";

export function OcrComponents() {
  const open = useStore((s) => s.componentsOpen);
  const locale = useStore((s) => s.locale);
  const root = useDialog(open, closeComponents);
  if (!open) return null;
  return (
    <div ref={root} className="metabox" role="dialog" aria-modal="true" aria-label={translate(locale, "ocr.components.title")}>
      <div className="ocr-components">
        <DialogHeader title={translate(locale, "ocr.components.title")} onClose={closeComponents} />
        <ComponentList />
      </div>
    </div>
  );
}

function ComponentList() {
  const { components, componentsJob, componentsError, componentsNotice, locale } = useStore(
    useShallow((s) => ({
      components: s.components,
      componentsJob: s.componentsJob,
      componentsError: s.componentsError,
      componentsNotice: s.componentsNotice,
      locale: s.locale,
    })),
  );
  const [picked, setPicked] = useState<string[] | null>(null);
  const [confirm, setConfirm] = useState(false);
  const t = (k: Key) => translate(locale, k);
  const busy = componentsJob !== null;
  const selected = components ? (picked ?? defaultSelection(components)) : [];
  const missing = components ? missingIds(components, selected) : [];

  return (
    <>
      <p>{t("ocr.components.intro")}</p>
      {componentsNotice && <p role="alert">{t(componentErrorKey(componentsNotice))}</p>}
      {componentsError && <p role="alert">{t(componentErrorKey(componentsError))}</p>}
      {!components && <p role="status">{t("ocr.components.loading")}</p>}
      {components && (
        <ComponentTable
          locale={locale}
          busy={busy}
          selected={selected}
          onPick={setPicked}
          onChanged={() => setConfirm(false)}
          components={components}
          t={t}
        />
      )}
      {components && !busy && confirm && (
        <div role="group" aria-label={t("ocr.components.confirmLabel")}>
          <p>{format(locale, "ocr.components.confirm", { size: formatMegabytes(locale, downloadBytes(components, selected)) })}</p>
          <button
            type="button"
            onClick={() => {
              setConfirm(false);
              installComponents(missing);
            }}
          >
            {t("ocr.components.download")}
          </button>
          <button type="button" onClick={() => setConfirm(false)}>
            {t("unsaved.cancel")}
          </button>
        </div>
      )}
      {componentsJob && (
        <div role="status">
          <p>{format(locale, "ocr.components.downloading", { id: componentsJob.id })}</p>
          <progress
            aria-label={t("ocr.components.progress")}
            value={componentsJob.total > 0 ? componentsJob.done : undefined}
            max={componentsJob.total > 0 ? componentsJob.total : undefined}
          />
          <button type="button" onClick={cancelComponents}>
            {t("ocr.cancel")}
          </button>
        </div>
      )}
      <div className="actions">
        {components && !busy && !confirm && (
          <Tip label={t("ocr.components.pickFirst")}>
            <button type="button" disabled={missing.length === 0} onClick={() => setConfirm(true)}>
              {t("ocr.components.install")}
            </button>
          </Tip>
        )}
        <button type="button" onClick={closeComponents}>
          {t("settings.close")}
        </button>
      </div>
    </>
  );
}

function ComponentTable({
  components,
  locale,
  busy,
  selected,
  onPick,
  onChanged,
  t,
}: {
  components: OcrStatus;
  locale: string;
  busy: boolean;
  selected: string[];
  onPick: (ids: string[]) => void;
  onChanged: () => void;
  t: (k: Key) => string;
}) {
  return (
    <table>
      <thead>
        <tr>
          <th scope="col">{t("ocr.components.item")}</th>
          <th scope="col">{t("ocr.components.size")}</th>
          <th scope="col">{t("ocr.components.licence")}</th>
          <th scope="col">{t("ocr.components.state")}</th>
          <th scope="col">
            <span className="sr-only">{t("ocr.components.actions")}</span>
          </th>
        </tr>
      </thead>
      <tbody>
        {allComponents(components).map((c) => {
          const state = !c.available ? "ocr.components.unavailable" : c.installed ? "ocr.components.installed" : "ocr.components.missing";
          const removeLabel = format(locale, "ocr.components.removeOne", { id: c.id });
          return (
            <tr key={c.id}>
              <td>
                <label>
                  <input
                    type="checkbox"
                    disabled={busy || !c.available || c.installed}
                    checked={selected.includes(c.id) && !c.installed}
                    onChange={(e) => {
                      onChanged();
                      onPick(e.target.checked ? [...selected, c.id] : selected.filter((x) => x !== c.id));
                    }}
                  />{" "}
                  <Tip label={c.id}>
                    <span>{languageKey(c.id) ? t(languageKey(c.id)!) : c.id}</span>
                  </Tip>
                </label>
              </td>
              <td>{formatMegabytes(locale, c.size)}</td>
              <td>{c.licence}</td>
              <td>{t(state as Key)}</td>
              <td>
                {c.installed && (
                  <Tip label={removeLabel}>
                    <button type="button" disabled={busy} aria-label={removeLabel} onClick={() => removeComponents([c.id])}>
                      {t("ocr.components.remove")}
                    </button>
                  </Tip>
                )}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
