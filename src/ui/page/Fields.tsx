import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { loadFields, setField, useStore, type FormField } from "../../state/store";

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
