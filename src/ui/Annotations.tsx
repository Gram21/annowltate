import { useEffect, useState, type KeyboardEvent } from "react";
import type { AnnotationItem } from "../model/doc";
import { annotationEntry } from "../model/annotations";
import type { Key } from "../model/i18n";
import { deleteAnnotation, loadAnnotations, replyAnnotation, setAnnotationContents, useStore } from "../state/store";
import { Icon } from "./icons";
import { Tip } from "./Tooltip";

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
  const selectAnnot = useStore((s) => s.selectAnnot);
  if (!items.length) return <p className="muted">{t("annotations.none")}</p>;
  const onListKey = (e: KeyboardEvent<HTMLUListElement>) => {
    const jumps = [...e.currentTarget.querySelectorAll<HTMLButtonElement>(".annot-jump")];
    const i = jumps.indexOf(e.target as HTMLButtonElement);
    const item = items[i];
    if (i < 0 || !item) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      jumps[(i + (e.key === "ArrowDown" ? 1 : jumps.length - 1)) % jumps.length]?.focus();
    } else if (e.key === "Delete") {
      e.preventDefault();
      deleteAnnotation(doc, item.page, item.index);
    }
  };
  return (
    <ul className="annots" onKeyDown={onListKey}>
      {items.map((a) => {
        const e = annotationEntry(a, t);
        return (
          <li key={`${rev}-${a.page}-${a.index}`}>
            <button
              className="annot-jump"
              onClick={() => {
                jumpTo(a.page);
                selectAnnot({ doc, page: a.page, index: a.index, rect: a.rect });
              }}
            >
              {e.swatch && <span aria-hidden="true" style={{ display: "inline-block", width: 10, height: 10, borderRadius: 2, background: e.swatch, marginInlineEnd: 4 }} />}
              <strong>{e.label}</strong> · {t("annotations.page")} {a.page + 1}
              {a.author && <span className="muted"> · {a.author}</span>}
            </button>
            {e.covered && <p className="muted">{e.covered}</p>}
              {a.editable ? (
              <textarea
                aria-label={t("annotations.contents")}
                defaultValue={a.contents}
                onBlur={(ev) => ev.currentTarget.value !== a.contents && setAnnotationContents(doc, a.page, a.index, ev.currentTarget.value)}
              />
            ) : (
              a.contents && <p className="muted">{a.contents}</p>
            )}
            <form
              onSubmit={(ev) => {
                ev.preventDefault();
                const input = ev.currentTarget.elements.namedItem("reply") as HTMLInputElement;
                if (!input.value.trim()) return;
                replyAnnotation(doc, a.page, a.index, input.value);
                input.value = "";
              }}
            >
              <input name="reply" aria-label={t("annotations.reply")} />
              <button type="submit">{t("annotations.replySend")}</button>
            </form>
            <Tip label={t("annotations.delete")}>
              <button className="annot-delete" aria-label={t("annotations.delete")} onClick={() => deleteAnnotation(doc, a.page, a.index)}>
                <Icon name="trash" size={14} />
              </button>
            </Tip>
          </li>
        );
      })}
    </ul>
  );
}
