import { useEffect, useState } from "react";
import type { AnnotationItem } from "../model/doc";
import type { Key } from "../model/i18n";
import { deleteAnnotation, loadAnnotations, setAnnotationContents, useStore } from "../state/store";
import { Icon } from "./icons";

export function Annotations({ doc, rev, t }: { doc: number; rev: number; t: (k: Key) => string }) {
  const [items, setItems] = useState<AnnotationItem[]>([]);
  useEffect(() => {
    let live = true;
    loadAnnotations(doc).then((a) => live && setItems(a), () => live && setItems([]));
    return () => {
      live = false;
    };
  }, [doc, rev]);
  const jumpTo = useStore((s) => s.jumpTo);
  if (!items.length) return <p className="muted">{t("annotations.none")}</p>;
  return (
    <ul className="annots">
      {items.map((a) => (
        <li key={`${rev}-${a.page}-${a.index}`}>
          <button className="annot-jump" onClick={() => jumpTo(a.page)}>
            <strong>{a.kind}</strong> · {t("annotations.page")} {a.page + 1}
            {a.author && <span className="muted"> · {a.author}</span>}
          </button>
          {a.editable ? (
            <textarea
              aria-label={t("annotations.contents")}
              defaultValue={a.contents}
              onBlur={(e) => e.currentTarget.value !== a.contents && setAnnotationContents(doc, a.page, a.index, e.currentTarget.value)}
            />
          ) : (
            a.contents && <p className="muted">{a.contents}</p>
          )}
          <button className="annot-delete" title={t("annotations.delete")} aria-label={t("annotations.delete")} onClick={() => deleteAnnotation(doc, a.page, a.index)}>
            <Icon name="trash" size={14} />
          </button>
        </li>
      ))}
    </ul>
  );
}
