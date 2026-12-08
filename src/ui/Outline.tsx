import { useEffect, useRef, useState } from "react";
import type { OutlineItem } from "../model/doc";
import { currentOutlinePath, samePath } from "../model/outline";
import { loadOutline, useStore } from "../state/store";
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
  const active = currentOutlinePath(items, current);
  useRevealCurrent(box, active?.join(".") ?? null);
  return <div ref={box}>{items.length ? <Tree items={items} active={active} /> : <p className="muted">{empty}</p>}</div>;
}

function Tree({ items, active, prefix = [] }: { items: OutlineItem[]; active: number[] | null; prefix?: number[] }) {
  const jumpTo = useStore((s) => s.jumpTo);
  return (
    <ul className="outline">
      {items.map((it, i) => {
        const path = [...prefix, i];
        return (
          <li key={i}>
            <button disabled={it.page === null} aria-current={samePath(active, path) ? "location" : undefined} onClick={() => it.page !== null && jumpTo(it.page)}>{it.title}</button>
            {it.children.length > 0 && <Tree items={it.children} active={active} prefix={path} />}
          </li>
        );
      })}
    </ul>
  );
}
