import type { Key } from "../model/i18n";
import { clearMarks, removeMark, run, useStore } from "../state/store";
import { Tip } from "./Tooltip";

export function RedactReview({ doc, t }: { doc: number; t: (k: Key) => string }) {
  const marks = useStore((s) => s.redactMarks[doc]);
  const asking = useStore((s) => s.redactAsk?.doc === doc);
  const jumpTo = useStore((s) => s.jumpTo);
  if (!marks?.length || asking) return null;
  return (
    <div className="banner redact-review" role="region" aria-label={t("redact.review")}>
      {t("redact.count").replace("{}", String(marks.length))}
      <ul>
        {marks.map((m, i) => (
          <li key={i}>
            <button onClick={() => jumpTo(m.page)}>{t("redact.markPage").replace("{}", String(m.page + 1))}</button>
            <Tip label={t("redact.remove").replace("{}", String(i + 1))}><button aria-label={t("redact.remove").replace("{}", String(i + 1))} onClick={() => removeMark(doc, i)}>×</button></Tip>
          </li>
        ))}
      </ul>
      <button onClick={() => run("redact.apply")}>{t("cmd.redactApply")}</button>
      <button onClick={() => clearMarks(doc)}>{t("redact.clear")}</button>
    </div>
  );
}
