import { isPublicBeta } from '../releaseProfile';
import { useWorkflowSettings } from '../hooks/useWorkflowSettings';
import { openWorkflowSettings } from '../api/workflowSettings';
import React, { useState, useEffect, useRef } from 'react';
import {
  ArrowUp,
  Plus,
  Sparkles,
  Check,
  ChevronDown,
  FolderPlus,
  FileText,
  Bookmark,
  Layers,
  HelpCircle,
  X,
  Globe,
  Info,
  Pencil,
  Search,
  BookOpen,
  Zap,
  Cpu,
  AlertCircle,
  LoaderCircle,
  type LucideIcon,
} from 'lucide-react';
import { WebSearchCapabilityBadge } from './ModelSelector';
import {
  getProviderCatalog,
  executePlanAction,
  createPage,
  saveArtifact,
} from '../api/ipc';
import { useAdaptiveStream } from '../hooks/useAdaptiveStream';
import { emitItemCreated, useDelayedPending } from '../utils/motion';
import { AdaptiveResponseRenderer } from './AdaptiveResponseRenderer';
import type {
  OperationalMode,
  ProviderEntry,
  ProviderModelEntry,
  StructuredPlanPreview,
  PlanProposedAction,
  RouterPlan,
  ProjectCardView,
  WebSearchMode,
  WebResearchResult,
} from '../types/sthira';

interface UniversalInputBarProps {
  onProjectSelect?: (projectId: string) => void;
  onOpenArtifact?: (artifactId: string, projectId?: string | null) => void;
  onRefresh?: () => void;
  onOpenFlow?: (mode: 'research' | 'plan' | 'capture', initialPrompt?: string) => void;
  onOpenSettings?: () => void;
  projects?: ProjectCardView[];
  /**
   * Phase 20: runs an autonomous research pipeline that streams directly into a new
   * page in the full-width center workspace. When provided, `Research` mode submits
   * through this instead of the legacy inline/flow path.
   */
  onStartResearch?: (
    query: string,
    mode: WebSearchMode,
    projectId?: string | null, templateId?: string | null, modelId?: string | null
  ) => Promise<WebResearchResult | null>;
  /**
   * Phase 20: creates a `Plan: <Goal>` draft and streams LLM tokens into the center
   * workspace document editor.
   */
  onStartPlan?: (goal: string, projectId?: string | null, templateId?: string | null, modelId?: string | null) => Promise<string | null>;
  initialInputVal?: string;
  initialMode?: OperationalMode;
  onDraftChange?: (val: string, mode: OperationalMode) => void;
}

export const UniversalInputBar: React.FC<UniversalInputBarProps> = ({
  onProjectSelect,
  onOpenArtifact,
  onRefresh,
  onOpenFlow,
  onOpenSettings,
  projects = [],
  onStartResearch,
  onStartPlan,
  initialInputVal = '',
  initialMode = 'capture',
  onDraftChange,
}) => {
  const workflows = useWorkflowSettings();
  const sessionModels = useRef<Partial<Record<OperationalMode, string>>>({});
  const [inputVal, setInputVal] = useState(initialInputVal);
  const [currentMode, setCurrentMode] = useState<OperationalMode>(initialMode);
  const [catalog, setCatalog] = useState<ProviderEntry[]>([]);
  const [selectedModel, setSelectedModel] = useState<ProviderModelEntry | null>(null);
  const [isModelDropdownOpen, setIsModelDropdownOpen] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const showSubmitSpinner = useDelayedPending(isLoading, 150);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [webSearchEnabled, setWebSearchEnabled] = useState(true);

  const modelSearchCapability = selectedModel?.web_search_capability || 'agentic_tool_call';
  const isUnsupported = modelSearchCapability === 'unsupported';
  const isEngineAugmented = modelSearchCapability === 'engine_augmented_only';

  useEffect(() => {
    if (isUnsupported) {
      setWebSearchEnabled(false);
    } else {
      setWebSearchEnabled(true);
    }
  }, [isUnsupported]);

  useEffect(() => {
    onDraftChange?.(inputVal, currentMode);
  }, [inputVal, currentMode, onDraftChange]);

  // Results state
  const [structuredPreview, setStructuredPreview] = useState<StructuredPlanPreview | null>(null);
  const [activePlan, setActivePlan] = useState<RouterPlan | null>(null);
  const [selectedProjectId, setSelectedProjectId] = useState<string>(projects[0]?.id || '');
  const [isAddPageDropdownOpen, setIsAddPageDropdownOpen] = useState(false);

  const {
    rawText: streamRawText,
    phases: streamPhases,
    decisions: streamDecisions,
    comparisonRows: streamComparisonRows,
    status: streamStatus,
    metrics: streamMetrics,
    basisFingerprint: streamBasisFingerprint,
    fallbackNotices: streamFallbackNotices,
    startStream,
    resetStream,
  } = useAdaptiveStream();

  const isAdaptiveStreaming = streamStatus === 'streaming';
  const hasStreamOutput =
    streamRawText.length > 0 ||
    streamPhases.length > 0 ||
    streamComparisonRows.length > 0 ||
    streamDecisions.length > 0;

  const handleLiveAdaptiveStream = async () => {
    if (!inputVal.trim() || isAdaptiveStreaming || currentMode === 'capture' || !ready) return;
    setStructuredPreview(null);
    setStatusMsg(null);
    try { await startStream(inputVal.trim(), currentMode, selectedModel?.id); }
    catch (error) { setStatusMsg(`Error: ${String(error)}`); }
  };

  const dropdownRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const input = inputRef.current;
    if (!input) return;
    input.style.height = 'auto';
    input.style.height = `${Math.min(input.scrollHeight, 240)}px`;
  }, [inputVal]);

  const modes: { mode: OperationalMode; label: string; icon: LucideIcon }[] = [
    { mode: 'capture', label: 'Capture', icon: Pencil },
    { mode: 'research', label: 'Research', icon: Search },
    { mode: 'plan', label: 'Plan', icon: BookOpen },
    { mode: 'act', label: 'Draft', icon: Zap },
  ].filter(item => !isPublicBeta() || item.mode === 'capture') as { mode: OperationalMode; label: string; icon: LucideIcon }[];

  // Fetch catalog on mount or refresh
  const loadCatalog = async () => {
    try {
      const cat = (await getProviderCatalog()) || [];
      setCatalog(cat);
      // If no selected model or currently selected model is no longer present, pick default
      setSelectedModel((current) => {
        if (current) {
          const stillExists = cat.some((p) => p.models.some((m) => m.id === current.id && m.is_enabled));
          if (stillExists) return current;
        }
        for (const prov of cat) {
          if (!prov.is_enabled) continue;
          const def = prov.models.find((m) => m.is_default && m.is_enabled);
          if (def) return def;
        }
        return null;
      });
    } catch (err) {
      console.error('Failed to load model catalog', err);
    }
  };

  useEffect(() => {
    loadCatalog();
    const refresh = () => { void loadCatalog(); };
    window.addEventListener('sthira:catalog-changed', refresh);
    return () => window.removeEventListener('sthira:catalog-changed', refresh);
  }, []);

  const workflowId = currentMode === 'act' ? 'draft' : currentMode;
  const workflowEnabled = currentMode === 'capture' || (!workflows.loading && !workflows.error && workflows.settings[workflowId as 'research' | 'plan' | 'draft'].enabled);
  const ready = currentMode === 'capture' || (workflowEnabled && !!selectedModel);
  useEffect(() => {
    if (currentMode === 'capture') return;
    const models = catalog.filter(provider => provider.is_enabled).flatMap(provider => provider.models.filter(model => model.is_enabled));
    const preference = workflows.settings[currentMode === 'act' ? 'draft' : currentMode];
    const id = sessionModels.current[currentMode] || preference.model_id;
    setSelectedModel((id ? models.find(model => model.id === id) : models.find(model => model.is_default)) || null);
  }, [currentMode, catalog, workflows.settings]);

  const handleToggleModelDropdown = () => {
    if (!isModelDropdownOpen) {
      loadCatalog();
    }
    setIsModelDropdownOpen((prev) => !prev);
  };

  // Update default project selection when projects change
  useEffect(() => {
    if (projects.length > 0 && !selectedProjectId) {
      setSelectedProjectId(projects[0].id);
    }
  }, [projects, selectedProjectId]);

  // Close dropdown on outside click
  useEffect(() => {
    const handleOutsideClick = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setIsModelDropdownOpen(false);
      }
    };
    if (isModelDropdownOpen) {
      document.addEventListener('mousedown', handleOutsideClick);
    }
    return () => {
      document.removeEventListener('mousedown', handleOutsideClick);
    };
  }, [isModelDropdownOpen]);

  // Tab key cycles through modes, Enter key executes
  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Tab' && !e.shiftKey && modes.length > 1) {
      e.preventDefault();
      const currentIndex = modes.findIndex((m) => m.mode === currentMode);
      const nextIndex = (currentIndex + 1) % modes.length;
      setCurrentMode(modes[nextIndex].mode);
    } else if (e.key === 'Escape') {
      document.querySelector<HTMLButtonElement>(`[data-testid="mode-btn-${currentMode}"]`)?.focus();
    } else if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      handleRoute();
    }
  };

  const handleRoute = async (e?: React.FormEvent, explicitMode?: OperationalMode) => {
    if (e) e.preventDefault();
    const trimmed = inputVal.trim();
    if (!trimmed || isLoading || isAdaptiveStreaming) return;

    const modeToRun = explicitMode || currentMode;
    if (modeToRun !== 'capture' && (workflows.loading || workflows.error || !workflows.settings[modeToRun === 'act' ? 'draft' : modeToRun].enabled || !selectedModel)) { openWorkflowSettings(); return; }

    setIsLoading(true);
    setStatusMsg(null);
    setStructuredPreview(null);
    setActivePlan(null);

    try {
      if (modeToRun === 'capture') {
        const firstLine = trimmed.split('\n')[0].replace(/^#*\s*/, '').trim();
        const title = firstLine.length > 50 ? `${firstLine.slice(0, 50)}...` : (firstLine || 'Captured Thought');
        const content = trimmed.startsWith('#') ? trimmed : `# ${title}\n\n${trimmed}`;

        const newArt = await createPage(null, title);
        await saveArtifact(newArt.id, content, title, null);
        emitItemCreated(newArt.id);

        setInputVal('');
        if (onRefresh) onRefresh();
        if (onOpenArtifact) {
          onOpenArtifact(newArt.id, null);
        }
      } else if (modeToRun === 'research' && onStartResearch) {
        // Phase 20: Research streams the autonomous pipeline straight into a new page in
        // the full-width center workspace. Pressing Enter navigates immediately — there is
        // no intermediate "[Research in Workspace]" confirmation step.
        setStatusMsg('Researching...');
        const result = await onStartResearch(
          trimmed,
          webSearchEnabled && !isUnsupported ? 'always_search' : 'local_vault_only',
          null, null, selectedModel?.id
        );
        if (!result) throw new Error('Research failed. Your original prompt is still here.');
        setInputVal('');
        if (onRefresh) onRefresh();
      } else if (modeToRun === 'plan' && onStartPlan) {
        // Phase 20: Plan creates a `Plan: <Goal>` draft and streams tokens into it.
        setStatusMsg('Planning...');
        const result = await onStartPlan(trimmed, null, null, selectedModel?.id);
        if (!result) throw new Error('Planning failed. Your original prompt is still here.');
        setInputVal('');
        if (onRefresh) onRefresh();
      } else if (modeToRun === 'plan' || modeToRun === 'research' || modeToRun === 'act') {
        const title = trimmed.replace(/^#*\s*/, '').trim();
        const cleanTitle = title.length > 60 ? `${title.slice(0, 60)}...` : title;
        const modelName = selectedModel?.display_name || selectedModel?.model_identifier || 'Active Model';
        const actionLabel = modeToRun === 'plan' ? 'Planning' : modeToRun === 'research' ? 'Researching' : 'Drafting';

        setStatusMsg(`${actionLabel} with ${modelName}...`);

        // Trigger real live adaptive LLM stream against configured/active model
        const streamedContent = await startStream(trimmed, modeToRun, selectedModel?.id);

        // Prepare rich document content using live streamed LLM tokens
        if (!streamedContent.trim()) throw new Error('The model returned no content. Your prompt has been kept.');
        const finalContent = streamedContent.trim().startsWith('#') ? streamedContent.trim() : `# ${cleanTitle}\n\n${streamedContent.trim()}`;

        // Create page with real LLM generated content and open in document editor
        const newArt = await createPage(null, cleanTitle);
        await saveArtifact(newArt.id, finalContent, cleanTitle, null);

        setInputVal('');
        if (onRefresh) onRefresh();
        if (onOpenArtifact) {
          onOpenArtifact(newArt.id, null);
        }
      }
    } catch (err: any) {
      console.error('Failed to execute mode action', err);
      setStatusMsg(`Error: ${err?.message || err}`);
    } finally {
      setIsLoading(false);
    }
  };

  // Execution handlers for Structured Plan actions
  const handleExecuteAction = async (action: PlanProposedAction) => {
    setIsLoading(true);
    try {
      const resId = await executePlanAction(action);
      setStatusMsg('Action executed successfully.');
      setStructuredPreview(null);
      setInputVal('');
      if (onRefresh) onRefresh();

      if (action.action_type === 'create_project' && onProjectSelect) {
        onProjectSelect(resId);
      }
    } catch (err: any) {
      setStatusMsg(`Failed to execute action: ${err?.message || err}`);
    } finally {
      setIsLoading(false);
    }
  };

  const handleCreateProjectAction = () => {
    if (!structuredPreview) return;
    const action = structuredPreview.proposed_actions.find(
      (a) => a.action_type === 'create_project'
    );
    if (action) {
      handleExecuteAction(action);
    }
  };

  const handleAddPageAction = (targetProjId?: string) => {
    if (!structuredPreview) return;
    const action = structuredPreview.proposed_actions.find(
      (a) => a.action_type === 'add_page_to_project'
    );
    if (action && action.action_type === 'add_page_to_project') {
      const projIdToUse = targetProjId || selectedProjectId || action.project_id;
      const targetProj = projects.find((p) => p.id === projIdToUse);
      const updatedAction: PlanProposedAction = {
        ...action,
        project_id: projIdToUse,
        project_name: targetProj ? targetProj.name : action.project_name,
      };
      handleExecuteAction(updatedAction);
    }
    setIsAddPageDropdownOpen(false);
  };

  const handleSaveStandaloneAction = () => {
    if (!structuredPreview) return;
    const action = structuredPreview.proposed_actions.find(
      (a) => a.action_type === 'save_standalone_note'
    );
    if (action) {
      handleExecuteAction(action);
    }
  };

  // Provider icon helper
  const getProviderIcon = (providerType?: string, providerId?: string) => {
    if (providerId === 'ollama' || providerType === 'ollama') return '🦙';
    if (providerId === 'anthropic' || providerType === 'anthropic') return '⚡';
    if (providerId === 'openrouter') return '🌐';
    if (providerId === 'groq') return '🚀';
    if (providerId === 'deepseek') return '🐋';
    if (providerId === 'openai') return '✨';
    return '☁️';
  };

  const modelChipLabel = selectedModel
    ? selectedModel.display_name.trim() || selectedModel.model_identifier.trim()
    : 'Select a model';

  useEffect(() => {
    if (!isModelDropdownOpen) return;
    const dismiss = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setIsModelDropdownOpen(false);
        dropdownRef.current?.querySelector('button')?.focus();
      }
    };
    document.addEventListener('keydown', dismiss);
    return () => document.removeEventListener('keydown', dismiss);
  }, [isModelDropdownOpen]);

  return (
    <div className="universal-input-card">
      <form onSubmit={handleRoute} className="universal-entry" aria-label="Capture or ask">
        <button type="button" onClick={() => onOpenFlow?.('capture')}
          aria-label="Add item" className="universal-add"><Plus size={20} /></button>
        <label htmlFor="home-universal-input" className="sr-only">Your thought or question</label>
        <textarea id="home-universal-input" ref={inputRef} rows={2} value={inputVal}
          onChange={(event) => setInputVal(event.target.value)} onKeyDown={handleKeyDown}
          placeholder={currentMode === 'capture' ? 'Save a thought in your own words…' : currentMode === 'research' ? 'What would you like to investigate?' : currentMode === 'plan' ? 'What would you like to achieve?' : 'What would you like to draft?'} aria-describedby="universal-key-hint" />
        <button type="submit" disabled={!ready || isLoading || isAdaptiveStreaming || !inputVal.trim()}
          aria-label="Submit input" className="universal-submit">
          {showSubmitSpinner ? <LoaderCircle size={20} className="animate-spin" /> : <ArrowUp size={22} />}
        </button>
      </form>
      <span id="universal-key-hint" className="sr-only">Enter to submit. Tab to switch modes. Escape to move to mode controls; Shift Tab to leave the input. Shift Enter for a new line.</span>

      {currentMode !== 'capture' && !ready && <p className="workflow-setup-notice" role="status">{workflows.loading ? 'Loading workflow settings…' : workflows.error ? 'Workflow settings are unavailable.' : !workflowEnabled ? 'Enable this workflow in Settings to continue.' : 'Choose an available model in Settings to continue.'} <button type="button" onClick={openWorkflowSettings}>Open Settings</button></p>}
      <div className="universal-controls">
        <div className="universal-modes" role="group" aria-label="Input mode">
          {modes.map(({ mode, label, icon: Icon }, index) => (
            <button key={mode} type="button" data-testid={`mode-btn-${mode}`}
              aria-pressed={currentMode === mode} data-unavailable={mode !== 'capture' && !workflows.settings[mode === 'act' ? 'draft' : mode].enabled} className="universal-mode"
              onClick={() => { setCurrentMode(mode); inputRef.current?.focus(); }}
              onKeyDown={(event) => {
                if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
                  event.preventDefault();
                  const next = modes[(index + (event.key === 'ArrowRight' ? 1 : modes.length - 1)) % modes.length].mode;
                  setCurrentMode(next);
                  document.querySelector<HTMLButtonElement>(`[data-testid="mode-btn-${next}"]`)?.focus();
                } else if (event.key === 'Enter' && inputVal.trim()) {
                  event.preventDefault();
                  handleRoute(undefined, mode);
                }
              }}><Icon size={16} /><span>{label}</span></button>
          ))}
        </div>
        {currentMode !== 'capture' && <div className="universal-options">
          <div className="universal-search">
            <button type="button" data-testid="toggle-web-search" disabled={isUnsupported}
              aria-label="Web search" aria-pressed={webSearchEnabled && !isUnsupported}
              onClick={() => { if (!isUnsupported) setWebSearchEnabled((enabled) => !enabled); }}
              title={isUnsupported ? 'Web search is disabled because the selected model is offline/unsupported.' : webSearchEnabled ? 'Web search is enabled' : 'Web search is disabled'}>
              <Globe size={16} /><span>Web {webSearchEnabled && !isUnsupported ? 'on' : 'off'}</span>
            </button>
            {isEngineAugmented && <span data-testid="web-search-engine-augmented-hint" title="Sthira provides web context to this model." className="universal-capability-hint"><Info size={14} /></span>}
            {isUnsupported && <span data-testid="web-search-unsupported-hint" className="universal-capability-hint">Offline</span>}
          </div>
          <div className="universal-model" ref={dropdownRef}>
            <button type="button" data-testid="home-model-selector" onClick={handleToggleModelDropdown}
              aria-label={selectedModel ? `Choose model: ${modelChipLabel}` : 'Select a model'}
              aria-expanded={isModelDropdownOpen} aria-controls="home-model-options"
              title={selectedModel ? `Switch model: ${modelChipLabel}` : 'Select a model or configure providers'} className="universal-model-trigger">
              <Cpu size={16} /><span>{modelChipLabel}</span><ChevronDown size={14} />
            </button>
            {isModelDropdownOpen && (
              <div id="home-model-options" className="universal-model-options sthira-popover" aria-label="Available models">
                <div className="universal-model-heading">Model for this session<span>{modelChipLabel}</span></div>
                {catalog.length === 0 && <p className="universal-model-empty">No models configured. Capture works without a model.</p>}
                {catalog.map((provider) => {
                  const enabledModels = provider.is_enabled ? provider.models.filter((model) => model.is_enabled) : [];
                  return <div key={provider.id} className="universal-provider-group">
                    <p>{getProviderIcon(provider.provider_type, provider.id)} {provider.display_name}</p>
                    {enabledModels.length === 0 ? <span className="universal-model-empty">No enabled models</span> : enabledModels.map((model) => (
                      <button type="button" key={model.id} aria-pressed={selectedModel?.id === model.id}
                        onClick={() => { sessionModels.current[currentMode] = model.id; setSelectedModel(model); setIsModelDropdownOpen(false); dropdownRef.current?.querySelector('button')?.focus(); }}>
                        <span className="universal-model-name"><span>{model.display_name || model.model_identifier}</span><small>{model.model_identifier}</small></span>
                        <WebSearchCapabilityBadge capability={model.web_search_capability} />
                        {selectedModel?.id === model.id && <Check size={16} />}
                      </button>
                    ))}
                  </div>;
                })}
                {(currentMode === 'plan' || currentMode === 'research') && (
                  <button type="button" onClick={handleLiveAdaptiveStream} disabled={!ready || isLoading || isAdaptiveStreaming || !inputVal.trim()} className="universal-live" title="Preview a live formatted response">
                    <Sparkles size={15} /> {isAdaptiveStreaming ? 'Streaming…' : 'Live Stream'}
                  </button>
                )}
                {onOpenSettings && <button type="button" className="universal-manage-models" onClick={() => { setIsModelDropdownOpen(false); onOpenSettings(); }}>Connect Providers &amp; Fetch Models <Plus size={16} /></button>}
              </div>
            )}
          </div>

        </div>}
      </div>

      {/* Status Notice */}
      {statusMsg && (
        <div role={statusMsg.startsWith('Error:') || statusMsg.startsWith('Failed') ? 'alert' : 'status'}
          className={`universal-status ${statusMsg.startsWith('Error:') || statusMsg.startsWith('Failed') ? 'universal-status-error' : ''}`}>
          {statusMsg.startsWith('Error:') || statusMsg.startsWith('Failed') ? <AlertCircle size={16} /> : <Info size={16} />}
          <span>{statusMsg}</span>
        </div>
      )}

      {/* Interactive Action Preview Card for Plan & Research Modes */}
      {structuredPreview && (
        <div className="sthira-motion-popover mt-4 pt-4 border-t border-[#ECE9E0] dark:border-[#2C2E27] bg-[#FAF8F3] dark:bg-[#161714] -mx-6 -mb-6 p-6 rounded-b-2xl space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <span className="px-2 py-0.5 rounded bg-[#282C25] dark:bg-[#383B32] text-white text-[10px] font-bold uppercase tracking-wider">
                {structuredPreview.mode} Mode
              </span>
              <span className="text-xs font-semibold text-[#1E201C] dark:text-[#EDEAE2]">
                {structuredPreview.summary}
              </span>
            </div>
            <button
              type="button"
              onClick={() => setStructuredPreview(null)}
              className="text-[#6E6D66] dark:text-[#9E9C93] hover:text-[#1E201C] dark:hover:text-[#EDEAE2] p-1 rounded-lg hover:bg-[#EFECE4] dark:hover:bg-[#22241F] transition-colors"
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          {/* Identified Phases */}
          {structuredPreview.identified_phases.length > 0 && (
            <div>
              <div className="text-[11px] font-bold uppercase tracking-wider text-[#6E6D66] dark:text-[#9E9C93] mb-1.5 flex items-center gap-1">
                <Layers className="w-3.5 h-3.5 text-[#282C25] dark:text-[#EDEAE2]" />
                Deconstructed Phases &amp; Milestones
              </div>
              <ul className="space-y-1 bg-[#FFFFFF] dark:bg-[#1C1D19] border border-[#E8E5DC] dark:border-[#2C2E27] rounded-xl p-3 text-xs text-[#1E201C] dark:text-[#EDEAE2]">
                {structuredPreview.identified_phases.map((phase, idx) => (
                  <li key={idx} className="flex items-start gap-2">
                    <span className="w-4 h-4 rounded-full bg-[#EFECE4] text-[#282C25] font-bold text-[10px] flex items-center justify-center shrink-0 mt-0.5">
                      {idx + 1}
                    </span>
                    <span>{phase}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {/* Open Questions */}
          {structuredPreview.open_questions.length > 0 && (
            <div>
              <div className="text-[11px] font-bold uppercase tracking-wider text-[#6E6D66] mb-1.5 flex items-center gap-1">
                <HelpCircle className="w-3.5 h-3.5 text-[#282C25]" />
                Unresolved Invariants &amp; Open Questions
              </div>
              <ul className="space-y-1 bg-[#FFFFFF] border border-[#E8E5DC] rounded-xl p-3 text-xs text-[#6E6D66]">
                {structuredPreview.open_questions.map((q, idx) => (
                  <li key={idx} className="flex items-start gap-1.5">
                    <span className="text-[#1E201C] font-semibold">•</span>
                    <span>{q}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {/* Three Concrete Action Buttons */}
          <div className="pt-2 flex flex-wrap items-center gap-2.5">
            {/* Action 1: Create as Project */}
            <button
              type="button"
              onClick={handleCreateProjectAction}
              disabled={isLoading}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-[#282C25] text-white text-xs font-semibold hover:opacity-90 transition-opacity cursor-pointer shadow-xs disabled:opacity-50"
            >
              <FolderPlus className="w-3.5 h-3.5" />
              <span>Create as Project</span>
            </button>

            {/* Action 2: Add Page to Project */}
            <div className="relative">
              <button
                type="button"
                onClick={() => setIsAddPageDropdownOpen((prev) => !prev)}
                disabled={isLoading}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-[#EFECE4] hover:bg-[#E5E1D6] text-[#1E201C] text-xs font-medium border border-[#E8E5DC] transition-colors cursor-pointer disabled:opacity-50"
              >
                <FileText className="w-3.5 h-3.5" />
                <span>
                  Add Page to Project{' '}
                  {selectedProjectId && projects.find((p) => p.id === selectedProjectId)
                    ? `(${projects.find((p) => p.id === selectedProjectId)?.name})`
                    : ''}
                </span>
                <ChevronDown className="w-3 h-3 text-[#6E6D66]" />
              </button>

              {isAddPageDropdownOpen && (
                <div className="sthira-motion-popover sthira-popover absolute left-0 bottom-full mb-1.5 w-60 bg-[#FFFFFF] border border-[#E8E5DC] rounded-xl shadow-xl z-50 p-2 space-y-1" data-placement="top">
                  <div className="text-[10px] font-bold text-[#8C8A82] uppercase tracking-wider px-2 py-0.5">
                    Select Target Project
                  </div>
                  {projects.length === 0 ? (
                    <button
                      type="button"
                      onClick={() => handleAddPageAction('default-active-proj')}
                      className="w-full text-left px-2 py-1.5 rounded-lg text-xs hover:bg-[#EFECE4] text-[#1E201C]"
                    >
                      Default Active Workspace
                    </button>
                  ) : (
                    projects.map((p) => (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => {
                          setSelectedProjectId(p.id);
                          handleAddPageAction(p.id);
                        }}
                        className="w-full text-left px-2 py-1.5 rounded-lg text-xs hover:bg-[#EFECE4] text-[#1E201C] flex items-center justify-between"
                      >
                        <span className="truncate">{p.name}</span>
                        {selectedProjectId === p.id && <Check className="w-3 h-3 shrink-0" />}
                      </button>
                    ))
                  )}
                </div>
              )}
            </div>

            {/* Action 3: Save Standalone Note */}
            <button
              type="button"
              onClick={handleSaveStandaloneAction}
              disabled={isLoading}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-[#EFECE4] hover:bg-[#E5E1D6] text-[#3A3B36] text-xs font-medium transition-colors cursor-pointer disabled:opacity-50"
            >
              <Bookmark className="w-3.5 h-3.5" />
              <span>Save Standalone Note</span>
            </button>
          </div>
        </div>
      )}

      {/* Legacy/Act Standard Plan Display */}
      {activePlan && (
        <div className="sthira-motion-popover mt-4 pt-4 border-t border-[#ECE9E0] bg-[#FAF8F3] -mx-6 -mb-6 p-6 rounded-b-2xl">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold uppercase tracking-wider text-[#6E6D66] flex items-center gap-1.5">
              <Sparkles className="w-3.5 h-3.5 text-[#282C25]" />
              Intent: {activePlan.intent_type.replace('_', ' ')}
            </span>
            <span className="text-xs text-[#6E6D66]">
              Confidence: {Math.round(activePlan.confidence * 100)}%
            </span>
          </div>

          <div className="text-sm text-[#1E201C] mb-3 leading-relaxed">
            {activePlan.payload?.answer || 'Synthesized plan ready.'}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => {
                setActivePlan(null);
                setInputVal('');
              }}
              className="px-3 py-1.5 rounded-lg bg-[#282C25] text-white text-xs font-medium hover:opacity-90 transition-opacity"
            >
              Done
            </button>
          </div>
        </div>
      )}

      {/* Live Live response Preview */}
      {hasStreamOutput && (
        <div className="sthira-motion-popover mt-4 pt-4 border-t border-[#ECE9E0] bg-[#FAF8F3] -mx-6 -mb-6 p-6 rounded-b-2xl space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <span className="px-2 py-0.5 rounded bg-[#282C25] text-white text-[10px] font-bold uppercase tracking-wider">
                Live response
              </span>
              <span className="text-xs font-semibold text-[#1E201C]">
                {currentMode.toUpperCase()} STREAM
              </span>
            </div>
            <button
              type="button"
              onClick={resetStream}
              className="text-[#6E6D66] hover:text-[#1E201C] p-1 rounded-lg hover:bg-[#EFECE4] transition-colors cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          <AdaptiveResponseRenderer
            rawText={streamRawText}
            phases={streamPhases}
            decisions={streamDecisions}
            comparisonRows={streamComparisonRows}
            status={streamStatus}
            metrics={streamMetrics}
            basisFingerprint={streamBasisFingerprint}
            fallbackNotices={streamFallbackNotices}
            projectId={selectedProjectId}
            onProjectCreated={(id) => {
              onRefresh?.();
              onProjectSelect?.(id);
            }}
            onOpenInEditor={async (content) => {
              const firstLine = content.split('\n')[0].replace(/^#*\s*/, '').trim();
              const pageTitle = firstLine.length > 50 ? `${firstLine.slice(0, 50)}...` : (firstLine || 'Synthesized Report');
              const newArt = await createPage(null, pageTitle);
              await saveArtifact(newArt.id, content, pageTitle, null);
              if (onRefresh) onRefresh();
              if (onOpenArtifact) onOpenArtifact(newArt.id, null);
            }}
          />
        </div>
      )}
    </div>
  );
};
