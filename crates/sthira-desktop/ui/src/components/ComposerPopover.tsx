import { useEffect, useLayoutEffect, useRef, type ReactNode, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { useAnchoredPopover } from '../hooks/useAnchoredPopover';

/** Composer controls stay anchored outside Home's scrolling/layout containers. */
export function ComposerPopover({ id, label, anchor, onClose, children, menu = false, wide = false }: {
  id: string; label: string; anchor: RefObject<HTMLButtonElement | null>;
  onClose: (restoreFocus?: boolean) => void; children: ReactNode; menu?: boolean; wide?: boolean;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const position = useAnchoredPopover(true, anchor, panel, id, 'left');
  const close = useRef(onClose);
  close.current = onClose;
  useLayoutEffect(() => {
    const focusTarget = panel.current?.querySelector<HTMLElement>('[aria-checked="true"], [aria-pressed="true"]')
      || panel.current?.querySelector<HTMLElement>('button, select, input') || panel.current;
    focusTarget?.focus();
  }, []);
  useEffect(() => {
    const outside = (event: Event) => {
      if (!anchor.current?.contains(event.target as Node) && !panel.current?.contains(event.target as Node)) close.current(false);
    };
    document.addEventListener('pointerdown', outside);
    document.addEventListener('focusin', outside);
    return () => { document.removeEventListener('pointerdown', outside); document.removeEventListener('focusin', outside); };
  }, [anchor]);
  return createPortal(<div ref={panel} id={id} role={menu ? 'menu' : 'dialog'} aria-label={label} tabIndex={-1}
    className={`composer-popover sthira-popover${wide ? ' composer-popover-wide' : ''}`} style={position}
    onKeyDown={event => {
      if (event.defaultPrevented) return;
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close.current(true); }
      if (event.key === 'Tab') {
        const controls = Array.from(panel.current?.querySelectorAll<HTMLElement>('button:not(:disabled), select:not(:disabled), input:not(:disabled), summary, a[href]') || [])
          .filter(control => !control.closest('details:not([open])') || control.tagName === 'SUMMARY');
        const edge = event.shiftKey ? controls[0] : controls[controls.length - 1];
        if (menu || controls.length === 0 || document.activeElement === edge) close.current(true);
      }
      if (menu && ['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
        event.preventDefault();
        const items = Array.from(panel.current?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]') || []);
        const index = items.indexOf(document.activeElement as HTMLButtonElement);
        const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : (index + (event.key === 'ArrowUp' ? -1 : 1) + items.length) % items.length;
        items[next]?.focus();
      }
    }}>{children}</div>, document.body);
}
