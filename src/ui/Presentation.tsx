import { useEffect, useRef, useState } from "react";
import { presentKey, idleState, wheelDirection, type Blank } from "../model/presentation";
import { translate } from "../model/i18n";
import { fitPresentation, leavePresentation, useStore } from "../state/store";

const pageCount = () => {
  const s = useStore.getState();
  return s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0);
};

export function Presentation() {
  const presentation = useStore((s) => s.presentation);
  const current = useStore((s) => s.current);
  const count = useStore((s) => (s.active === null ? 0 : (s.docs[s.active]?.pages.length ?? 0)));
  const locale = useStore((s) => s.locale);
  const [blank, setBlank] = useState<Blank>(null);
  const [buffer, setBuffer] = useState("");
  const [hidden, setHidden] = useState(false);
  const wheelAt = useRef(0);
  const active = presentation !== null;

  useEffect(() => {
    if (!active) {
      setBlank(null);
      setBuffer("");
      return;
    }
    fitPresentation();
    const onResize = () => fitPresentation();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, [active]);

  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const step = presentKey(e.key, e.shiftKey, { count: pageCount(), current: useStore.getState().current, buffer, blank });
      setBuffer(step.buffer);
      setBlank(step.blank);
      if (!step.handled) return;
      e.preventDefault();
      if (step.exit) void leavePresentation();
      else if (step.page !== undefined) useStore.getState().goPage(step.page);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, buffer, blank]);

  useEffect(() => {
    if (!active) return;
    const onClick = () => {
      if (blank) {
        setBlank(null);
        return;
      }
      useStore.getState().goPage(useStore.getState().current + 1);
    };
    window.addEventListener("click", onClick);
    return () => window.removeEventListener("click", onClick);
  }, [active, blank]);

  useEffect(() => {
    if (!active) return;
    const onWheel = (e: WheelEvent) => {
      const now = Date.now();
      const dir = wheelDirection(e.deltaY, now, wheelAt.current);
      if (dir === 0 || blank) return;
      wheelAt.current = now;
      useStore.getState().goPage(useStore.getState().current + dir);
    };
    window.addEventListener("wheel", onWheel, { passive: true });
    return () => window.removeEventListener("wheel", onWheel);
  }, [active, blank]);

  useEffect(() => {
    if (!active) return;
    let last = Date.now();
    let timer = 0;
    const check = () => {
      const idle = idleState(last, Date.now());
      setHidden(idle.hidden);
      if (!idle.hidden) timer = window.setTimeout(check, idle.recheckIn);
    };
    const move = () => {
      last = Date.now();
      window.clearTimeout(timer);
      check();
    };
    check();
    window.addEventListener("pointermove", move);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("pointermove", move);
      setHidden(false);
    };
  }, [active]);

  useEffect(() => {
    document.documentElement.toggleAttribute("data-pointer-hidden", active && hidden);
  }, [active, hidden]);

  if (!active) return null;
  return (
    <>
      <p className="sr-only" role="status">{translate(locale, "presentation.page").replace("{}", String(current + 1)).replace("{}", String(count))}</p>
      {buffer && <div className="presentation-entry" aria-hidden="true">{buffer}</div>}
      {blank && <div className="presentation-blank" data-blank={blank} aria-hidden="true" />}
    </>
  );
}
