import { useEffect, useRef, useState } from "react";
import type { OutlineItem } from "../model/doc";
import { translate } from "../model/i18n";
import { currentOutlinePath, samePath } from "../model/outline";
import { loadOutline, useStore } from "../state/store";
import { Icon } from "./icons";
import { useRevealCurrent } from "./useRevealCurrent";

export function Outline({ doc, rev, empty }: { doc: number; rev: number; empty: string }) {
  const [items, setItems] = useState<OutlineItem[]>([]);
  const current = useStore((s) => s.current);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let live = true;
    loadOutline(doc).then((o) => live && setItems(o), () => live && setItems([]));
    return () => {
      live = false;
    };
  }, [doc, rev]);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const active = currentOutlinePath(items, current);
  const key = active?.join(".") ?? null;
  const [seen, setSeen] = useState<string | null>(null);
  if (key !== seen) {
    setSeen(key);
    if (active) setOpen((o) => new Set([...o, ...active.slice(0, -1).map((_, i) => active.slice(0, i + 1).join("."))]));
  }
  const toggle = (k: string) => setOpen((o) => (o.has(k) ? new Set([...o].filter((x) => x !== k)) : new Set([...o, k])));
  useRevealCurrent(box, key);
  return <div ref={box}>{items.length ? <Tree items={items} active={active} open={open} toggle={toggle} /> : <p className="muted">{empty}</p>}</div>;
}

type TreeProps = { items: OutlineItem[]; active: number[] | null; open: ReadonlySet<string>; toggle: (k: string) => void; prefix?: number[] };

function Tree({ items, active, open, toggle, prefix = [] }: TreeProps) {
  const jumpTo = useStore((s) => s.jumpTo);
  const locale = useStore((s) => s.locale);
  return (
    <ul className="outline">
      {items.map((it, i) => {
        const path = [...prefix, i];
        const k = path.join(".");
        const expanded = open.has(k);
        return (
          <li key={i}>
            <div className="outline-row">
              {it.children.length > 0 ? (
                <button type="button" className="outline-toggle" aria-expanded={expanded} aria-label={translate(locale, expanded ? "outline.collapse" : "outline.expand").replace("{}", it.title)} onClick={() => toggle(k)}>
                  <Icon name="down" size={12} />
                </button>
              ) : (
                <span className="outline-toggle" />
              )}
              <button disabled={it.page === null} aria-current={samePath(active, path) ? "location" : undefined} onClick={() => it.page !== null && jumpTo(it.page)}>{it.title}</button>
            </div>
            {expanded && it.children.length > 0 && <Tree items={it.children} active={active} open={open} toggle={toggle} prefix={path} />}
          </li>
        );
      })}
    </ul>
  );
}
