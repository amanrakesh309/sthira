import { useEffect, useRef } from 'react';
import { listen } from '@tauri-apps/api/event';
import { isTauri } from '../api/ipc';

export type ApplicationMenuAction = 'search' | 'settings' | 'appearance' | 'help' | 'documentation' | 'shortcuts' | 'changelog';
const allowed = new Set<ApplicationMenuAction>(['search', 'settings', 'appearance', 'help', 'documentation', 'shortcuts', 'changelog']);

/** Native menus open existing presentation surfaces; they cannot publish or mutate workspace data. */
export function useApplicationMenu(onAction: (action: ApplicationMenuAction) => void) {
  const current = useRef(onAction);
  current.current = onAction;
  useEffect(() => {
    if (!isTauri) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<string>('sthira-menu-action', event => {
      if (!disposed && allowed.has(event.payload as ApplicationMenuAction)) current.current(event.payload as ApplicationMenuAction);
    }).then(stop => { if (disposed) stop(); else unlisten = stop; }).catch(error => {
      console.error('Could not connect application menu actions', error);
    });
    return () => { disposed = true; unlisten?.(); };
  }, []);
}
