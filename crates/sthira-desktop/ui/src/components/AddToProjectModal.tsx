import React, { useState, useRef, useEffect } from 'react';
import { useDialogFocus } from '../hooks/useDialogFocus';
import { FolderPlus, Folder, Check } from 'lucide-react';
import { addArtifactToProject } from '../api/ipc';
import type { WorkspaceTreeProject } from '../types/sthira';

interface AddToProjectModalProps {
  isOpen: boolean;
  artifactId: string | null;
  artifactTitle?: string;
  projects: WorkspaceTreeProject[];
  onClose: () => void;
  onAdded: () => void;
}

export const AddToProjectModal: React.FC<AddToProjectModalProps> = ({
  isOpen,
  artifactId,
  artifactTitle,
  projects,
  onClose,
  onAdded,
}) => {
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const dialog = useRef<HTMLDivElement>(null);
  useDialogFocus(isOpen && !!artifactId, dialog, onClose);
  useEffect(() => { setSelectedProjectId(null); setError(null); }, [isOpen, artifactId]);

  if (!isOpen || !artifactId) return null;

  const handleConfirm = async () => {
    if (!selectedProjectId || isSubmitting) return;
    setIsSubmitting(true);
    setError(null);
    try {
      await addArtifactToProject(artifactId, selectedProjectId);
      onAdded();
      onClose();
    } catch (err: any) {
      console.error('Failed to add artifact to project', err);
      setError(err?.toString() || 'Failed to add to project');
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="sthira-motion-backdrop fixed inset-0 z-50 flex items-center justify-center bg-black/40 backdrop-blur-xs p-4">
      <div ref={dialog} role="dialog" aria-modal="true" aria-labelledby="add-project-title" className="sthira-motion-dialog bg-[var(--sthira-surface)] border border-sthira-border rounded-2xl shadow-2xl w-full max-w-md overflow-hidden text-sthira-text">
        {/* Header */}
        <div className="px-6 py-4 border-b border-[var(--sthira-border-strong)] flex items-center justify-between bg-[var(--sthira-surface-muted)]/50">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-xl bg-[var(--sthira-surface-muted)] border border-[var(--sthira-border-strong)] flex items-center justify-center text-[var(--sthira-primary)]">
              <FolderPlus className="w-4 h-4" />
            </div>
            <div>
              <h2 id="add-project-title" className="text-sm font-bold text-sthira-text">Add to Project</h2>
              <p className="text-xs text-[var(--sthira-text-muted)] truncate max-w-xs">
                &ldquo;{artifactTitle || 'Untitled Note'}&rdquo;
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close Add to Project"
            className="p-1 rounded-lg text-[var(--sthira-text-muted)] hover:text-[var(--sthira-text)] hover:bg-[var(--sthira-surface-muted)] transition-colors cursor-pointer"
          >
            ✕
          </button>
        </div>

        {/* Project List */}
        <div className="p-6 space-y-3 text-xs">
          {error && (
            <div className="p-2.5 rounded-xl bg-red-50 border border-red-200 text-red-700 text-xs">
              {error}
            </div>
          )}

          <p className="text-[11px] font-bold text-[var(--sthira-text-muted)] uppercase tracking-wider">
            Select Destination Project
          </p>

          {projects.length === 0 ? (
            <p className="text-xs text-[var(--sthira-text-muted)] italic py-4 text-center">
              No projects created yet. Create a project first.
            </p>
          ) : (
            <div className="max-h-60 overflow-y-auto space-y-1.5 pr-1">
              {projects.map((proj) => {
                const isSelected = selectedProjectId === proj.id;
                return (
                  <button
                    type="button"
                    aria-label={`Select project ${proj.name}`}
                    aria-pressed={isSelected}
                    key={proj.id}
                    data-testid={`select-project-${proj.id}`}
                    onClick={() => setSelectedProjectId(proj.id)}
                    className={`w-full text-left p-3 rounded-xl border transition-colors duration-150 cursor-pointer flex items-center justify-between ${
                      isSelected
                        ? 'border-[var(--sthira-primary)] bg-[var(--sthira-surface-muted)]/80 shadow-xs'
                        : 'border-[var(--sthira-border-strong)] bg-sthira-surface hover:bg-[var(--sthira-surface-muted)]'
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <Folder className="w-4 h-4 text-[var(--sthira-primary)] shrink-0" />
                      <div>
                        <div className="font-semibold text-xs text-[var(--sthira-text)] truncate">
                          {proj.name}
                        </div>
                        {proj.purpose && (
                          <div className="text-[10px] text-[var(--sthira-text-muted)] truncate max-w-xs">
                            {proj.purpose}
                          </div>
                        )}
                      </div>
                    </div>
                    {isSelected && <Check className="w-4 h-4 text-[var(--sthira-primary)] shrink-0" />}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-6 py-4 border-t border-[var(--sthira-border-strong)] bg-[var(--sthira-surface-muted)] flex items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-xl text-xs font-medium text-[var(--sthira-text-muted)] hover:bg-[var(--sthira-surface-muted)] transition-colors cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="button"
            data-testid="btn-confirm-add-to-project"
            disabled={!selectedProjectId || isSubmitting}
            onClick={handleConfirm}
            className="px-5 py-2 rounded-xl text-xs font-semibold bg-[var(--sthira-primary)] text-white hover:opacity-90 transition-opacity cursor-pointer shadow-xs disabled:opacity-40"
          >
            {isSubmitting ? 'Adding...' : 'Add to Project'}
          </button>
        </div>
      </div>
    </div>
  );
};

export default AddToProjectModal;
