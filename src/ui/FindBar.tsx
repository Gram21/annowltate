import { useEffect, useRef } from "react";
import { runSearch, stepHit, useStore } from "../state/store";

export function FindBar({ placeholder }: { placeholder: string }) {
  const find = useStore((s) => s.find);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);
  return (
    <div className="findbar">
      <input
        ref={ref}
        defaultValue={find?.query ?? ""}
        aria-label={placeholder}
        placeholder={placeholder}
        onChange={(e) => void runSearch(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") stepHit(e.shiftKey ? -1 : 1);
          if (e.key === "Escape") useStore.setState({ findOpen: false });
        }}
      />
      {find && <span role="status">{find.hits.length === 0 ? 0 : find.index + 1} / {find.hits.length}</span>}
    </div>
  );
}
