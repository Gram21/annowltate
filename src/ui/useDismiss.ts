import { useEffect, useLayoutEffect, useRef, type KeyboardEvent as ReactKeyboardEvent, type RefObject } from "react";

export type DismissOptions = {
  /** Close when the window loses focus (default true). */
  closeOnBlur?: boolean;
  /** Close on Tab in addition to Escape (default false). */
  closeOnTab?: boolean;
  /** Element to refocus when dismissed via keyboard (Escape / Tab). */
  restoreFocus?: RefObject<HTMLElement | null> | (() => HTMLElement | null);
  /** Stop propagation of Escape when handled (default false). */
  stopEscape?: boolean;
};

/**
 * Dismisses a menu or popover on outside pointerdown (capture phase), Escape (and optionally Tab),
 * and window blur, restoring focus on keyboard dismissal when requested.
 */
export function useDismiss(
  open: boolean,
  ref: RefObject<HTMLElement | null>,
  onClose: (restoreFocus: boolean) => void,
  options: DismissOptions = {},
): void {
  const { closeOnBlur = true, closeOnTab = false, restoreFocus, stopEscape = false } = options;
  const latest = useRef({ onClose, restoreFocus });
  useLayoutEffect(() => {
    latest.current = { onClose, restoreFocus };
  }, [onClose, restoreFocus]);

  useEffect(() => {
    if (!open) return;
    const focusBack = () => {
      const target = latest.current.restoreFocus;
      const el = typeof target === "function" ? target() : target?.current;
      el?.focus();
    };
    const onPointerDown = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) latest.current.onClose(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" || (closeOnTab && e.key === "Tab")) {
        if (stopEscape || closeOnTab) e.preventDefault();
        if (stopEscape) e.stopPropagation();
        latest.current.onClose(true);
        focusBack();
      }
    };
    const onBlur = () => latest.current.onClose(false);
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown);
    if (closeOnBlur) window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown);
      if (closeOnBlur) window.removeEventListener("blur", onBlur);
    };
  }, [open, ref, closeOnBlur, closeOnTab, stopEscape]);
}

/** Handles ArrowDown / ArrowUp / Home / End navigation across menu items inside a menu element. */
export function handleMenuArrows(
  e: ReactKeyboardEvent<HTMLElement>,
  selector = '[role="menuitem"]:not(:disabled), [role="menuitemradio"]:not(:disabled)',
): boolean {
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>(selector)];
  if (items.length === 0) return false;
  const i = items.indexOf(document.activeElement as HTMLElement);
  const move = (n: number) => {
    e.preventDefault();
    items[(n + items.length) % items.length]?.focus();
  };
  if (e.key === "ArrowDown") {
    move(i < 0 ? 0 : i + 1);
    return true;
  }
  if (e.key === "ArrowUp") {
    move(i < 0 ? items.length - 1 : i - 1);
    return true;
  }
  if (e.key === "Home") {
    move(0);
    return true;
  }
  if (e.key === "End") {
    move(items.length - 1);
    return true;
  }
  return false;
}
