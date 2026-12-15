import React, { useEffect } from 'react';
import { RotateCcw, X } from 'lucide-react';
import { publishPriorityToast } from '../utils/motion';

interface UndoToastProps {
  message: string;
  onUndo: () => void;
  onClose: () => void;
  placement?: 'viewport' | 'workspace';
}

export const UndoToast: React.FC<UndoToastProps> = ({
  message,
  onUndo,
  onClose,
  placement = 'viewport',
}) => {
  useEffect(() => {
    if (placement !== 'viewport') return;
    publishPriorityToast(true);
    return () => publishPriorityToast(false);
  }, [placement]);
  const positionClass =
    placement === 'workspace'
      ? 'focus-undo-slot'
      : 'fixed bottom-6 right-6 z-50';
  return (
    <div
      data-testid="undo-toast"
      data-placement={placement}
      className={`${positionClass} sthira-motion-toast flex flex-wrap items-center gap-x-3 gap-y-2 bg-sthira-primary text-sthira-on-primary px-4 py-3 rounded-xl shadow-lg border border-transparent`}
    >
      <span role="status" className="min-w-0 text-sm font-medium">{message}</span>
      <div className="flex items-center gap-2 shrink-0 ml-auto">
        <button
          type="button"
          data-testid="undo-toast-btn"
          onClick={onUndo}
          className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border border-current bg-transparent hover:opacity-80 text-xs font-semibold text-sthira-on-primary transition-colors"
        >
          <RotateCcw className="w-3.5 h-3.5" />
          Undo
        </button>
        <button
          type="button"
          onClick={onClose}
          aria-label="Close"
          className="text-sthira-on-primary hover:opacity-80 p-0.5 rounded transition-colors"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
};
