import React from 'react';
import { Sparkles, Check, X } from 'lucide-react';
import type { ProposalView } from '../types/sthira';

interface AmbientProposalPillProps {
  proposal: ProposalView;
  onAccept: (proposalId: string) => void;
  onDismiss: (proposalId: string) => void;
}

export const AmbientProposalPill: React.FC<AmbientProposalPillProps> = ({
  proposal,
  onAccept,
  onDismiss,
}) => {
  return (
    <div className="bg-sthira-canvas border border-sthira-border rounded-xl p-3 shadow-sm hover:border-sthira-border-strong transition-colors duration-150">
      <div className="flex items-center gap-1.5 text-xs font-semibold text-[#8C6D1F] mb-1">
        <Sparkles className="w-3.5 h-3.5" />
        Suggested Link
      </div>
      <p className="text-xs text-sthira-text mb-2 leading-relaxed font-medium">
        Link with &ldquo;{proposal.target_title}&rdquo;
      </p>
      {proposal.reason && (
        <p className="text-[11px] text-sthira-text-muted mb-2.5 line-clamp-2">
          {proposal.reason}
        </p>
      )}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => onAccept(proposal.id)}
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-sthira-primary text-sthira-on-primary text-xs font-medium hover:opacity-90 transition-opacity"
        >
          <Check className="w-3 h-3" />
          Accept
        </button>
        <button
          type="button"
          onClick={() => onDismiss(proposal.id)}
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-sthira-surface-muted hover:bg-sthira-surface-muted text-sthira-text text-xs font-medium transition-colors"
        >
          <X className="w-3 h-3" />
          Dismiss
        </button>
      </div>
    </div>
  );
};
