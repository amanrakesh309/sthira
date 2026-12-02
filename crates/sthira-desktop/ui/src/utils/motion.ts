import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';

export const MOTION_DURATIONS = {
  instant: 95,
  fast: 140,
  base: 190,
  layout: 210,
  ack: 520,
} as const;

export const ITEM_CREATED_EVENT = 'sthira:item-created';
const PRIORITY_TOAST_EVENT = 'sthira:priority-toast-changed';

export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return false;
  }
  try {
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  } catch {
    return false;
  }
}

export function usePrefersReducedMotion(): boolean {
  const [reduced, setReduced] = useState<boolean>(() => prefersReducedMotion());
  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => setReduced(mq.matches);
    update();
    if (typeof mq.addEventListener === 'function') {
      mq.addEventListener('change', update);
      return () => mq.removeEventListener('change', update);
    }
    return undefined;
  }, []);
  return reduced;
}

/**
 * Delays showing a pending spinner until `delayMs` elapses so fast local actions
 * do not flicker, while cleaning up on completion, unmount, and vault reset.
 */
export function useDelayedPending(pending: boolean, delayMs = 150): boolean {
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    setVisible(false);
    if (!pending) return;
    const timer = delayMs > 0 ? window.setTimeout(() => setVisible(true), delayMs) : null;
    if (timer === null) setVisible(true);
    const reset = () => {
      if (timer !== null) window.clearTimeout(timer);
      setVisible(false);
    };
    window.addEventListener('sthira:vault-reset', reset);
    return () => {
      if (timer !== null) window.clearTimeout(timer);
      window.removeEventListener('sthira:vault-reset', reset);
    };
  }, [pending, delayMs]);
  return pending && visible;
}

type GhostKind = 'dialog' | 'backdrop' | 'drawer' | 'popover';
interface ActiveGhost {
  el: HTMLElement;
  timer: number;
  key?: string;
  stopReduced?: () => void;
}

const activeGhosts = new Set<ActiveGhost>();
const MAX_GHOSTS = 4;
let vaultResetWired = false;

function removeGhost(entry: ActiveGhost) {
  window.clearTimeout(entry.timer);
  entry.stopReduced?.();
  activeGhosts.delete(entry);
  entry.el.remove();
}

export function clearAllExitGhosts(matchingKey?: string) {
  for (const entry of Array.from(activeGhosts)) {
    if (!matchingKey || entry.key === matchingKey) {
      removeGhost(entry);
    }
  }
}

function ensureVaultResetCleanup() {
  if (vaultResetWired || typeof window === 'undefined') return;
  vaultResetWired = true;
  window.addEventListener('sthira:vault-reset', () => {
    clearAllExitGhosts();
  });
}

export function spawnExitGhost(
  rect: DOMRect | null | undefined,
  kind: GhostKind,
  options?: { key?: string; borderRadius?: string; durationMs?: number; background?: string },
) {
  if (typeof document === 'undefined' || prefersReducedMotion()) return;
  if (kind !== 'backdrop' && (!rect || rect.width <= 0 || rect.height <= 0)) return;
  ensureVaultResetCleanup();

  if (options?.key) {
    clearAllExitGhosts(options.key);
  }
  while (activeGhosts.size >= MAX_GHOSTS) {
    const oldest = activeGhosts.values().next().value;
    if (!oldest) break;
    removeGhost(oldest);
  }

  const el = document.createElement('div');
  el.className = 'sthira-exit-ghost';
  el.setAttribute('aria-hidden', 'true');
  el.setAttribute('data-kind', kind);
  if (kind !== 'backdrop' && rect) {
    el.style.left = `${rect.left}px`;
    el.style.top = `${rect.top}px`;
    el.style.width = `${rect.width}px`;
    el.style.height = `${rect.height}px`;
    if (options?.borderRadius) {
      el.style.borderRadius = options.borderRadius;
    }
  }
  if (options?.background) el.style.background = options.background;
  document.body.appendChild(el);

  const duration = options?.durationMs ?? (kind === 'popover' ? MOTION_DURATIONS.instant : MOTION_DURATIONS.fast);
  const entry: ActiveGhost = {
    el,
    key: options?.key,
    timer: window.setTimeout(() => removeGhost(entry), duration + 60),
  };
  el.addEventListener('animationend', () => removeGhost(entry), { once: true });
  activeGhosts.add(entry);
  if (typeof window.matchMedia === 'function') {
    const mq=window.matchMedia('(prefers-reduced-motion: reduce)');
    const changed=()=>{if(mq.matches)removeGhost(entry);};
    mq.addEventListener?.('change',changed);
    entry.stopReduced=()=>mq.removeEventListener?.('change',changed);
  }
}

/** Interactive overlays close synchronously; only their backdrop fades out.
 * A blank panel is not a visual snapshot and must never flash over the workspace.
 */
export function useOverlayExitGhost(open: boolean, panelRef: RefObject<HTMLElement | null>, kind: GhostKind, key: string) {
  const wasOpen=useRef(open);
  const backdrop=useRef<string | undefined>(undefined);
  useLayoutEffect(()=>{
    if(open){
      clearAllExitGhosts(key);clearAllExitGhosts(key+':backdrop');
      const parent=panelRef.current?.parentElement;
      if(parent)backdrop.current=getComputedStyle(parent).backgroundColor;
    } else if(wasOpen.current && kind==='dialog') {
      spawnExitGhost(null,'backdrop',{key:key+':backdrop',background:backdrop.current});
    }
    wasOpen.current=open;
  },[open,panelRef,kind,key]);
  useEffect(()=>()=>{clearAllExitGhosts(key);clearAllExitGhosts(key+':backdrop');},[key]);
}

const activeFlips = new Map<HTMLElement, () => void>();

export function captureFlipRects(container: HTMLElement | null, selector: string, idAttr: string): Map<string, DOMRect> {
  const rects = new Map<string, DOMRect>();
  if (!container || prefersReducedMotion()) return rects;
  for (const el of Array.from(container.querySelectorAll<HTMLElement>(selector)).slice(0,24)) {
    const id = el.getAttribute(idAttr), rect = el.getBoundingClientRect();
    if (id && rect.width > 0 && rect.height > 0) rects.set(id,rect);
  }
  return rects;
}

export function animateFlipGroup(container: HTMLElement | null, selector: string, idAttr: string, prevRects: Map<string, DOMRect>): () => void {
  if (!container || !prevRects.size || prefersReducedMotion()) return () => {};
  // Complete all reads before changing any transforms.
  const moves = Array.from(container.querySelectorAll<HTMLElement>(selector)).slice(0,24).flatMap(el => {
    const prev = prevRects.get(el.getAttribute(idAttr) || '');
    if (!prev) return [];
    const next=el.getBoundingClientRect(), dx=prev.left-next.left, dy=prev.top-next.top;
    return Math.abs(dx)>=1 || Math.abs(dy)>=1 ? [{el,dx,dy}] : [];
  });
  if (!moves.length) return () => {};
  let raf=0, cancelled=false;
  const cleanups: (()=>void)[]=[];
  for (const {el,dx,dy} of moves) {
    activeFlips.get(el)?.();
    const previousTransition=el.style.transition, previousTransform=el.style.transform;
    let timer: number | undefined;
    const end = (event: TransitionEvent) => {if(event.target===el && event.propertyName==='transform')cleanup();};
    const cleanup = () => {
      if (timer!==undefined) window.clearTimeout(timer);
      el.removeEventListener('transitionend',end);
      if(activeFlips.get(el)!==cleanup)return;
      activeFlips.delete(el);el.style.transition=previousTransition;el.style.transform=previousTransform;
    };
    activeFlips.set(el,cleanup);cleanups.push(cleanup);
    el.style.transition='none';el.style.transform='translate3d('+dx+'px, '+dy+'px, 0)';
    el.addEventListener('transitionend',end);
    timer=window.setTimeout(cleanup,MOTION_DURATIONS.layout+100);
  }
  void container.offsetHeight;
  const mq=typeof window.matchMedia==='function'?window.matchMedia('(prefers-reduced-motion: reduce)'):null;
  const dispose=()=>{cancelled=true;window.cancelAnimationFrame(raf);cleanups.forEach(clean=>clean());mq?.removeEventListener?.('change',changed);window.removeEventListener('sthira:vault-reset',dispose);};
  const changed=()=>{if(mq?.matches)dispose();};
  mq?.addEventListener?.('change',changed);window.addEventListener('sthira:vault-reset',dispose);
  raf=window.requestAnimationFrame(()=>{
    if(cancelled)return;
    for(let i=0;i<moves.length;i++){
      const {el}=moves[i];
      if(activeFlips.get(el)!==cleanups[i])continue;
      el.style.transition='transform var(--sthira-motion-layout, 210ms) var(--sthira-ease-layout, ease-out)';el.style.transform='';
    }
  });
  const lastCleanup=window.setTimeout(dispose,MOTION_DURATIONS.layout+120);
  return ()=>{window.clearTimeout(lastCleanup);dispose();};
}

export function emitItemCreated(id: string) {
  if (!id || typeof window === 'undefined') return;
  window.dispatchEvent(new CustomEvent(ITEM_CREATED_EVENT, { detail: { id } }));
}

export function useCreatedHighlight(durationMs = 650): [string | null, (id: string) => void] {
  const [recentId, setRecentId] = useState<string | null>(null);
  const timerRef = useRef<number | null>(null);

  const clear = () => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    setRecentId(null);
  };

  const trigger = (id: string) => {
    if (!id) return;
    if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    setRecentId(id);
    timerRef.current = window.setTimeout(() => {
      timerRef.current = null;
      setRecentId(null);
    }, durationMs);
  };

  useEffect(() => {
    const onCreated = (event: Event) => {
      const detail = (event as CustomEvent<{ id?: string }>).detail;
      if (detail?.id) trigger(detail.id);
    };
    const onReset = () => clear();
    window.addEventListener(ITEM_CREATED_EVENT, onCreated);
    window.addEventListener('sthira:vault-reset', onReset);
    return () => {
      window.removeEventListener(ITEM_CREATED_EVENT, onCreated);
      window.removeEventListener('sthira:vault-reset', onReset);
      clear();
    };
  }, [durationMs]);

  return [recentId, trigger];
}

let activePriorityToasts = 0;

export function publishPriorityToast(active: boolean) {
  activePriorityToasts = Math.max(0, activePriorityToasts + (active ? 1 : -1));
  if (typeof window !== 'undefined') {
    window.dispatchEvent(new Event(PRIORITY_TOAST_EVENT));
  }
}

export function usePriorityToastActive(): boolean {
  const [active, setActive] = useState(() => activePriorityToasts > 0);
  useEffect(() => {
    const sync = () => setActive(activePriorityToasts > 0);
    sync();
    window.addEventListener(PRIORITY_TOAST_EVENT, sync);
    window.addEventListener('sthira:vault-reset', sync);
    return () => {
      window.removeEventListener(PRIORITY_TOAST_EVENT, sync);
      window.removeEventListener('sthira:vault-reset', sync);
    };
  }, []);
  return active;
}
