import { cloneElement, useEffect, useId, useLayoutEffect, useRef, useState, type HTMLAttributes, type MouseEvent, type PointerEvent, type FocusEvent, type ReactElement } from "react";
import { createPortal } from "react-dom";
import { translate } from "../model/i18n";
import { useStore } from "../state/store";

const DELAY_MS = 400;
const HIDE_MS = 150;
const GAP = 6;
const EDGE = 8;

type Trigger = HTMLAttributes<HTMLElement> & { disabled?: boolean };
type Box = { top: number; bottom: number; left: number; width: number };
type Size = { width: number; height: number };
type Place = { top: number; left: number };

export function placeTip(anchor: Box, tip: Size, view: Size): Place {
  const below = anchor.bottom + GAP;
  const above = anchor.top - GAP - tip.height;
  const top = below + tip.height + EDGE <= view.height || above < EDGE ? below : above;
  const left = Math.max(EDGE, Math.min(anchor.left + anchor.width / 2 - tip.width / 2, view.width - tip.width - EDGE));
  return { top, left };
}

function chain<E>(own: ((e: E) => void) | undefined, mine: (e: E) => void): (e: E) => void {
  return (e) => {
    own?.(e);
    mine(e);
  };
}

export function Tip({ label, shortcuts = [], children }: { label: string; shortcuts?: string[]; children: ReactElement<Trigger> }) {
  const id = useId();
  const locale = useStore((s) => s.locale);
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<Place | null>(null);
  const anchor = useRef<HTMLElement | null>(null);
  const tip = useRef<HTMLDivElement>(null);
  const focused = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const later = (ms: number, fn: () => void) => {
    clearTimeout(timer.current);
    timer.current = setTimeout(fn, ms);
  };

  useEffect(() => () => clearTimeout(timer.current), []);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open]);
  useLayoutEffect(() => {
    if (!open || !anchor.current || !tip.current) return;
    const view = { width: window.innerWidth, height: window.innerHeight };
    setPlace(placeTip(anchor.current.getBoundingClientRect(), tip.current.getBoundingClientRect(), view));
  }, [open]);

  const enter = (e: PointerEvent<HTMLElement>) => {
    anchor.current = e.currentTarget;
    later(DELAY_MS, () => setOpen(true));
  };
  const leave = () => {
    clearTimeout(timer.current);
    if (!focused.current) later(HIDE_MS, () => setOpen(false));
  };
  const focus = (e: FocusEvent<HTMLElement>) => {
    focused.current = true;
    anchor.current = e.currentTarget;
    clearTimeout(timer.current);
    setOpen(true);
  };
  const blur = () => {
    focused.current = false;
    clearTimeout(timer.current);
    setOpen(false);
  };

  const shortcutLabel = translate(locale, "tip.shortcut");
  const off = children.props.disabled === true;
  const trigger = cloneElement(children, {
    disabled: undefined,
    "aria-disabled": off ? true : undefined,
    onClick: off ? (e: MouseEvent<HTMLElement>) => e.preventDefault() : children.props.onClick,
    "aria-describedby": open ? id : children.props["aria-describedby"],
    onPointerEnter: chain(children.props.onPointerEnter, enter),
    onPointerLeave: chain(children.props.onPointerLeave, leave),
    onFocus: chain(children.props.onFocus, focus),
    onBlur: chain(children.props.onBlur, blur),
  });

  return (
    <>
      {trigger}
      {open && createPortal(
        <div
          ref={tip}
          id={id}
          role="tooltip"
          className="tooltip"
          style={place ? { top: place.top, left: place.left } : { top: 0, left: 0, visibility: "hidden" }}
          onPointerEnter={() => clearTimeout(timer.current)}
          onPointerLeave={() => {
            if (!focused.current) later(HIDE_MS, () => setOpen(false));
          }}
        >
          <span>{label}</span>
          {shortcuts.length > 0 && <span className="tooltip-key"><span className="sr-only">{shortcutLabel}: </span>{shortcuts.join(", ")}</span>}
        </div>,
        document.body,
      )}
    </>
  );
}
