import { useEffect, useRef } from "react";
import { runSearch, stepHit, useStore } from "../state/store";

const SEARCH_DEBOUNCE_MS = 120;

export function FindBar({ placeholder }: { placeholder: string }) {
  const find = useStore((s) => s.find);
  const ref = useRef<HTMLInputElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
    return () => clearTimeout(timer.current);
  }, []);
  return (
    <div className="findbar">
      <input
        ref={ref}
        defaultValue={find?.query ?? ""}
        aria-label={placeholder}
        placeholder={placeholder}
        onChange={(e) => {
          const query = e.target.value;
          clearTimeout(timer.current);
          if (query === "") void runSearch("");
          else timer.current = setTimeout(() => void runSearch(query), SEARCH_DEBOUNCE_MS);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            clearTimeout(timer.current);
            const query = e.currentTarget.value;
            if (query !== (useStore.getState().find?.query ?? "")) void runSearch(query);
            else stepHit(e.shiftKey ? -1 : 1);
          }
          if (e.key === "Escape") useStore.setState({ findOpen: false });
        }}
      />
      {find && <span role="status">{find.hits.length === 0 ? 0 : find.index + 1} / {find.hits.length}</span>}
    </div>
  );
}
