import { useEffect, useState } from "react";
import type { OutlineItem } from "../model/doc";
import { loadOutline, useStore } from "../state/store";

export function Outline({ doc, rev, empty }: { doc: number; rev: number; empty: string }) {
  const [items, setItems] = useState<OutlineItem[]>([]);
  useEffect(() => {
    let live = true;
    loadOutline(doc).then((o) => live && setItems(o), () => live && setItems([]));
    return () => {
      live = false;
    };
  }, [doc, rev]);
  return items.length ? <Tree items={items} /> : <p className="muted">{empty}</p>;
}

function Tree({ items }: { items: OutlineItem[] }) {
  const jumpTo = useStore((s) => s.jumpTo);
  return (
    <ul className="outline">
      {items.map((it, i) => (
        <li key={i}>
          <button disabled={it.page === null} onClick={() => it.page !== null && jumpTo(it.page)}>{it.title}</button>
          {it.children.length > 0 && <Tree items={it.children} />}
        </li>
      ))}
    </ul>
  );
}
