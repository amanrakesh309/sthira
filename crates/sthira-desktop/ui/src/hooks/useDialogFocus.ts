import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';

export interface DialogFocusOptions {
  /** Release containment for an explicit focus handoff before unmount. */
  shouldContainFocus?: () => boolean;
  /** Keep fixed header/footer controls from scrolling their enclosing dialog during Tab wrapping. */
  preventScrollOnWrap?: boolean;
  /** Extra containers (such as portaled popovers owned by this dialog) included in focus & Tab wrapping. */
  extraContainers?: () => (HTMLElement | null)[];
  /** Element to focus when the dialog opens if focus is not already inside it. */
  initialFocus?: RefObject<HTMLElement | null>;
  /** Explicit opener reference to restore focus to on close when still connected. */
  restoreFocusTarget?: RefObject<HTMLElement | null>;
  /** Optional predicate controlling whether closing should restore focus to the opener. */
  shouldRestoreFocus?: () => boolean;
}

const FOCUSABLE_SELECTOR =
  'button:not(:disabled), input:not(:disabled):not([type="hidden"]), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex]:not([tabindex="-1"])';

// Only the most recently opened dialog owns keyboard/focus containment.
const activeDialogs: object[] = [];

function collectFocusable(containers: (HTMLElement | null)[]): HTMLElement[] {
  const seen = new Set<HTMLElement>();
  const result: HTMLElement[] = [];
  for (const container of containers) {
    if (!container) continue;
    for (const el of container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)) {
      if (seen.has(el)) continue;
      if (el.hasAttribute('disabled') || el.tabIndex < 0) continue;
      if (el.closest('[hidden], [inert], [aria-hidden="true"]')) continue;
      const details = el.closest('details');
      if (details && !details.open && !el.closest('summary')) continue;
      const style = typeof window !== 'undefined' ? window.getComputedStyle(el) : null;
      if (style && (style.display === 'none' || style.visibility === 'hidden')) continue;
      seen.add(el);
      result.push(el);
    }
  }
  return result;
}

/** Focus, Tab trapping, and Escape dismissal for dialogs; captures the opener before children autofocus. */
export function useDialogFocus(
  open: boolean,
  panel: RefObject<HTMLElement | null>,
  onClose: () => void,
  options?: DialogFocusOptions
) {
  const close = useRef(onClose);
  close.current = onClose;
  const optsRef = useRef(options);
  optsRef.current = options;
  const wasOpen = useRef(false);
  const returnFocus = useRef<HTMLElement | null>(null);
  // Capture before descendants commit autofocus, so closing returns to the opener.
  if (open && !wasOpen.current && typeof document !== 'undefined') returnFocus.current = document.activeElement as HTMLElement;
  wasOpen.current = open;
  useEffect(() => {
    if (!open) return;
    const previous = returnFocus.current;
    const owner = {};
    activeDialogs.push(owner);
    const isTop = () => activeDialogs[activeDialogs.length - 1] === owner;
    const allContainers = () => [panel.current, ...(optsRef.current?.extraContainers?.() || [])];
    const elements = () => collectFocusable(allContainers());
    const insideContainers = (target: Element | null) =>
      Boolean(target && allContainers().some((c) => c && c.contains(target)));

    let lastInside: HTMLElement | null = null;
    const containFocus = () => {
      if (!isTop() || optsRef.current?.shouldContainFocus?.() === false) return;
      if (insideContainers(document.activeElement)) {
        lastInside = document.activeElement as HTMLElement;
        return;
      }
      // Editors may schedule focus in an animation frame after a dialog opens.
      const target = lastInside?.isConnected && !lastInside.hasAttribute('disabled')
        ? lastInside : optsRef.current?.initialFocus?.current || elements()[0] || panel.current;
      target?.focus({ preventScroll: true });
    };
    if (!insideContainers(document.activeElement)) {
      const target = optsRef.current?.initialFocus?.current || elements()[0];
      target?.focus();
    }
    const focusWrapped = (target: HTMLElement | undefined) => target?.focus(optsRef.current?.preventScrollOnWrap ? { preventScroll: true } : undefined);
    containFocus();
    const keys = (event: KeyboardEvent) => {
      if (event.defaultPrevented || !isTop()) return;
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        close.current();
        return;
      }
      // WebKitGTK can report native Shift+Tab as Unidentified while retaining code=Tab.
      if (event.key === 'Tab' || (event.key === 'Unidentified' && event.code === 'Tab')) {
        const controls = elements();
        if (controls.length === 0) {
          event.preventDefault();
          return;
        }
        const active = document.activeElement as HTMLElement | null;
        if (!active || !insideContainers(active)) {
          event.preventDefault();
          focusWrapped(event.shiftKey ? controls[controls.length - 1] : controls[0]);
          return;
        }
        if (event.shiftKey && active === controls[0]) {
          event.preventDefault();
          focusWrapped(controls[controls.length - 1]);
        } else if (!event.shiftKey && active === controls[controls.length - 1]) {
          event.preventDefault();
          focusWrapped(controls[0]);
        }
      }
    };
    document.addEventListener('keydown', keys);
    document.addEventListener('focusin', containFocus);
    return () => {
      const index = activeDialogs.indexOf(owner);
      if (index !== -1) activeDialogs.splice(index, 1);
      document.removeEventListener('keydown', keys);
      document.removeEventListener('focusin', containFocus);
      if (optsRef.current?.shouldRestoreFocus && !optsRef.current.shouldRestoreFocus()) return;
      const explicit = optsRef.current?.restoreFocusTarget?.current;
      const target = explicit && explicit.isConnected ? explicit : previous;
      if (target?.isConnected && typeof target.focus === 'function') target.focus();
    };
  }, [open, panel]);
}
