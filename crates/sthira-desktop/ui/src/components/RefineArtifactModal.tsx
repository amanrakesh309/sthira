import { useWorkflowSettings } from '../hooks/useWorkflowSettings';
import { openWorkflowSettings } from '../api/workflowSettings';
import { createPortal } from 'react-dom';
import '../styles/page-dialogs.css';
import React, { useState, useEffect, useRef, useCallback } from 'react';
import { X, RefreshCw, Loader2, History } from 'lucide-react';
import { ModelSelector } from './ModelSelector';
import { getProviderCatalog, refineArtifact, cancelRequest } from '../api/ipc';
import { useDialogFocus } from '../hooks/useDialogFocus';
import type { ProviderModelEntry, ProviderEntry } from '../types/sthira';

export interface DocumentDraftSnapshot {
  content: string;
  title: string;
}

export interface RefineArtifactModalProps {
  isOpen: boolean;
  onClose: () => void;
  artifactId: string;
  artifactTitle: string;
  baseContent?: string;
  baseTitle?: string;
  onRefined: (
    newContent: string,
    targetArtifactId?: string,
    baseSnapshot?: DocumentDraftSnapshot,
    changeSetId?: string
  ) => void;
  models?: ProviderModelEntry[];
}

export const RefineArtifactModal: React.FC<RefineArtifactModalProps> = ({
  isOpen,
  onClose,
  artifactId,
  artifactTitle,
  baseContent,
  baseTitle,
  onRefined,
  models: propModels,
}) => {
  const workflows = useWorkflowSettings();
  const explicitModel = useRef(false);
  const activeRequestIdRef = useRef<string | null>(null);
  const cancelInFlightRef = useRef<string | null>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const critiqueRef = useRef<HTMLTextAreaElement>(null);

  const requestCancellation = useCallback(async (reqId: string) => {
    if (cancelInFlightRef.current === reqId) return;
    cancelInFlightRef.current = reqId;
    try {
      const accepted = await cancelRequest(reqId);
      if (accepted) {
        if (activeRequestIdRef.current === reqId) {
          activeRequestIdRef.current = null;
        }
      }
    } catch {
      if (activeRequestIdRef.current === reqId) {
        activeRequestIdRef.current = null;
      }
    } finally {
      if (cancelInFlightRef.current === reqId) {
        cancelInFlightRef.current = null;
      }
    }
  }, []);
  const draftEnabled = !workflows.loading && !workflows.error && workflows.settings.draft.enabled;
  const [critique, setCritique] = useState('');
  const [webSearch, setWebSearch] = useState(false);
  const [selectedModelId, setSelectedModelId] = useState<string | null>(null);
  const [availableModels, setAvailableModels] = useState<ProviderModelEntry[]>(propModels || []);
  const [catalog, setCatalog] = useState<ProviderEntry[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [catalogError, setCatalogError] = useState('');
  const [catalogLoading, setCatalogLoading] = useState(false);

  // Invalidate and cancel any in-flight request when the active artifact changes or modal unmounts
  useEffect(() => {
    return () => {
      const req = activeRequestIdRef.current;
      if (req) {
        activeRequestIdRef.current = null;
        void cancelRequest(req);
      }
    };
  }, [artifactId]);

  useEffect(() => {
    if (!isOpen) {
      const req = activeRequestIdRef.current;
      if (req) {
        void requestCancellation(req);
      }
      setError(null);
      setIsLoading(false);
      return;
    }

    let current = true;
    setCatalogError('');
    if (propModels?.length) {
      setAvailableModels(propModels);
      setCatalogLoading(false);
    } else {
      setCatalogLoading(true);
      getProviderCatalog().then(cat => {
        if (!current) return;
        setCatalog(cat);
        setAvailableModels(cat.filter(provider => provider.is_enabled).flatMap(provider =>
          provider.models.filter(model => model.is_enabled)));
      }).catch(() => {
        if (current) { setCatalog([]); setAvailableModels([]); setCatalogError('Couldn’t load your models. Close this dialog and try again.'); }
      }).finally(() => { if (current) setCatalogLoading(false); });
    }
    return () => { current = false; };
  }, [isOpen, propModels]);

  useEffect(() => {
    if (!isOpen) { explicitModel.current = false; return; }
    if (!explicitModel.current && !workflows.loading) setSelectedModelId(workflows.settings.draft.model_id || availableModels.find(model => model.is_default)?.id || null);
  }, [isOpen, availableModels, workflows.settings.draft.model_id, workflows.loading]);

  const handleCancel = useCallback(() => {
    const reqToCancel = activeRequestIdRef.current;
    if (reqToCancel) {
      void requestCancellation(reqToCancel);
    }
    setIsLoading(false);
    onClose();
  }, [onClose, requestCancellation]);

  useDialogFocus(isOpen, dialogRef, handleCancel, {
    initialFocus: critiqueRef,
    extraContainers: () => [
      document.querySelector('[data-testid="model-selector-dropdown"]') as HTMLElement | null,
    ],
  });

  if (!isOpen) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!draftEnabled || !availableModels.some(model => model.id === selectedModelId) || !critique.trim() || isLoading) return;

    const targetArtifactId = artifactId;
    const baseSnapshot: DocumentDraftSnapshot = {
      content: baseContent ?? '',
      title: baseTitle ?? artifactTitle ?? '',
    };
    const requestId = crypto.randomUUID();
    activeRequestIdRef.current = requestId;
    setIsLoading(true);
    setError(null);

    try {
      const outcome = await refineArtifact(
        targetArtifactId,
        critique.trim(),
        selectedModelId,
        webSearch,
        requestId
      );
      if (activeRequestIdRef.current !== requestId || targetArtifactId !== artifactId) return;
      activeRequestIdRef.current = null;
      setIsLoading(false);
      const refinedText = typeof outcome === 'string' ? outcome : outcome.content_md;
      const changeSetId = typeof outcome === 'string' ? undefined : outcome.change_set_id;
      onRefined(refinedText, targetArtifactId, baseSnapshot, changeSetId);
      setCritique('');
      onClose();
    } catch (err: any) {
      if (activeRequestIdRef.current !== requestId) return;
      setError(typeof err === 'string' ? err : err?.message || 'Refinement failed.');
    } finally {
      if (activeRequestIdRef.current === requestId) {
        setIsLoading(false);
        activeRequestIdRef.current = null;
      }
    }
  };

  const selectedModel =
    availableModels.find(
      (m) => m.model_identifier === selectedModelId || m.id === selectedModelId
    ) || null;

  return createPortal(
    <div role="presentation" className="page-dialog-layer sthira-motion-backdrop"
      onMouseDown={event => { if (event.target === event.currentTarget) handleCancel(); }}>
      <div ref={dialogRef} role="dialog" aria-modal="true" aria-labelledby="refine-modal-title"
        data-testid="refine-artifact-modal" className="refine-dialog sthira-motion-dialog">
        <header className="refine-heading">
          <div><h2 id="refine-modal-title">Refine page</h2>
            <p className="refine-document-title" title={artifactTitle}>{artifactTitle || 'Untitled page'}</p>
          </div>
          <button type="button" aria-label="Close refine modal" data-testid="btn-close-refine-modal"
            className="page-dialog-icon" onClick={handleCancel}><X size={18} /></button>
        </header>
        <form onSubmit={handleSubmit} className="refine-form">
          <div className="refine-body">
            {workflows.loading ? <p role="status">Loading workflow settings…</p> : workflows.error ?
              <p role="alert" className="page-dialog-error">Couldn’t load workflow settings. Close this dialog and try again.</p> :
              !draftEnabled && <p className="workflow-setup-notice">Enable Draft to refine this page. <button type="button" onClick={() => { handleCancel(); openWorkflowSettings(); }}>Open Settings</button></p>}
            {(error || catalogError) && <p role="alert" className="page-dialog-error">{error || catalogError}</p>}
            <div className="refine-field">
              <label htmlFor="critique-prompt">What would you like to change?</label>
              <textarea ref={critiqueRef} id="critique-prompt" data-testid="textarea-critique-prompt" rows={5}
                value={critique} onChange={event => setCritique(event.target.value)} disabled={isLoading}
                placeholder="Make the explanation clearer, expand an example, or check a specific claim…" />
            </div>
            <div className="refine-field">
              <span id="refine-model-label">Model</span>
              <div className="refine-model-picker" role="group" aria-labelledby="refine-model-label">
                <ModelSelector selectedModel={selectedModel} selectedModelId={selectedModelId}
                  onSelectModel={model => { explicitModel.current = true; setSelectedModelId(model.id); }}
                  models={availableModels} catalog={catalog} size="md" variant="quiet"
                  disabled={isLoading || catalogLoading || !!catalogError} dataTestId="refine-model-selector" />
              </div>
              {catalogLoading && <p className="refine-hint" role="status">Loading models…</p>}
              {!catalogLoading && !catalogError && !availableModels.length && <p className="refine-hint">Connect a model in Settings → AI &amp; Models.</p>}
            </div>
            <label className="refine-web-option">
              <input type="checkbox" data-testid="checkbox-web-search-refine" checked={webSearch}
                disabled={isLoading} onChange={event => setWebSearch(event.target.checked)} />
              <span><strong>Search the web</strong><small>Look for new evidence while refining this page.</small></span>
            </label>
            <p className="refine-recovery-note"><History size={16} aria-hidden="true" />
              <span>The result updates this page. You can undo the refinement after it is applied.</span></p>
          </div>
          <footer className="refine-footer">
            <button type="button" data-testid="btn-cancel-refine-modal" onClick={handleCancel}
              className="sthira-button-secondary">{isLoading ? 'Stop refinement' : 'Cancel'}</button>
            <button type="submit" data-testid="btn-run-refinement" className="sthira-button-primary"
              disabled={!draftEnabled || catalogLoading || !availableModels.some(model => model.id === selectedModelId) || !critique.trim() || isLoading}>
              {isLoading ? <Loader2 size={16} className="animate-spin" /> : <RefreshCw size={16} />}
              {isLoading ? 'Refining…' : 'Refine page'}
            </button>
          </footer>
        </form>
      </div>
    </div>, document.body,
  );
};
