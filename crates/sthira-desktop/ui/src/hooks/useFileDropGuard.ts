import { useEffect } from 'react';

// Native drop interception is disabled so editor drags can reach WebKit.
// OS files still enter through the explicit, validated file pickers.
export function useFileDropGuard() {
  useEffect(() => {
    const guard = (event: DragEvent) => {
      if (!event.dataTransfer?.types.includes('Files')) return;
      event.preventDefault();
      event.stopPropagation();
    };
    window.addEventListener('dragover', guard, true);
    window.addEventListener('drop', guard, true);
    return () => {
      window.removeEventListener('dragover', guard, true);
      window.removeEventListener('drop', guard, true);
    };
  }, []);
}
