import { ComposerPopover } from './ComposerPopover';
import { WorkspaceAnswerResult } from './WorkspaceAnswerResult';
import { askWorkspace, cancelWorkspaceAnswer, type WorkspaceAnswer } from '../api/workspaceAnswers';
import {HomeDictation} from './HomeDictation';
import '../styles/page-media.css';
import { isPublicBeta, floatingDictationEnabled } from '../releaseProfile';
import { useWorkflowSettings } from '../hooks/useWorkflowSettings';
import { openWorkflowSettings } from '../api/workflowSettings';
import React, { useState, useEffect, useRef } from 'react';
import {
  ArrowUp,
  MessageCircle,
  SlidersHorizontal,
  Square,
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

export type HomeComposerWorkflow = OperationalMode | 'ask';
export type HomeComposerContext = {
  modelIds: Partial<Record<HomeComposerWorkflow, string>>;
  sourceProjectId: string | null;
  webSearchEnabled: boolean;
};

interface UniversalInputBarProps {
  registerBeforeLeave?: (guard: (() => Promise<boolean>) | null) => void;
  onProjectSelect?: (projectId: string) => void;
  onOpenArtifact?: (artifactId: string, projectId?: string | null) => void;
  onRefresh?: () => void;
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
    projectId?: string | null, templateId?: string | null, modelId?: string | null, scopeProjectId?: string | null
  ) => Promise<WebResearchResult | null>;
  /**
   * Phase 20: creates a `Plan: <Goal>` draft and streams LLM tokens into the center
   * workspace document editor.
   */
  onStartPlan?: (goal: string, projectId?: string | null, templateId?: string | null, modelId?: string | null) => Promise<string | null>;
  initialInputVal?: string;
  initialMode?: HomeComposerWorkflow;
  initialContext?: HomeComposerContext;
  onDraftChange?: (val: string, mode: HomeComposerWorkflow, expectedPreviousText?: string, context?: HomeComposerContext) => void;
}

export const UniversalInputBar: React.FC<UniversalInputBarProps> = ({
  registerBeforeLeave,
  onProjectSelect,
  onOpenArtifact,
  onRefresh,
  onOpenSettings,
  projects = [],
  onStartResearch,
  onStartPlan,
  initialInputVal = '',
  initialMode = 'capture',
  initialContext,
  onDraftChange,
}) => {
  const workflows = useWorkflowSettings();
  const sessionModels = useRef<Partial<Record<HomeComposerWorkflow, string>>>({ ...initialContext?.modelIds });
  const [inputVal, setInputVal] = useState(initialInputVal);
  const [dictationActive, setDictationActive] = useState(false);
  const dictationActiveRef = useRef(false);
  const [dictationTarget, setDictationTarget] = useState<HTMLDivElement | null>(null);
  const [dictationEpoch, setDictationEpoch] = useState(0);
  const draftRevision = useRef(0);
  const speechInsertion = useRef<{text: string; revision: number; start: number; end: number} | null>(null);
  const [currentMode, setCurrentMode] = useState<HomeComposerWorkflow>(isPublicBeta() ? 'capture' : initialMode);
  const [catalog, setCatalog] = useState<ProviderEntry[]>([]);
  const [selectedModel, setSelectedModel] = useState<ProviderModelEntry | null>(null);
  const [openControl, setOpenControl] = useState<'workflow' | 'model' | 'sources' | null>(null);
  const [sourceProjectId, setSourceProjectId] = useState<string | null>(initialContext?.sourceProjectId ?? null);
  const [answer, setAnswer] = useState<WorkspaceAnswer | null>(null);
  const activeAnswer = useRef<string | null>(null);
  const answerEpoch = useRef(0);
  const [isLoading, setIsLoading] = useState(false);
  const showSubmitSpinner = useDelayedPending(isLoading, 150);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [webSearchEnabled, setWebSearchEnabled] = useState(initialContext?.webSearchEnabled ?? false);

  const modelSearchCapability = selectedModel?.web_search_capability || 'agentic_tool_call';
  const isUnsupported = modelSearchCapability === 'unsupported';

  useEffect(() => {
    if (isUnsupported) {
      setWebSearchEnabled(false);
    }
  }, [isUnsupported]);

  const draftContext = (): HomeComposerContext => ({
    modelIds: { ...sessionModels.current }, sourceProjectId, webSearchEnabled,
  });
  useEffect(() => {
    onDraftChange?.(inputVal, currentMode, undefined, draftContext());
  }, [inputVal, currentMode, selectedModel?.id, sourceProjectId, webSearchEnabled, openControl, onDraftChange]);

  useEffect(() => {
    if (!floatingDictationEnabled()) return;
    registerBeforeLeave?.(async () => {
      if (!dictationActiveRef.current) return true;
      setStatusMsg('Finish or cancel dictation before leaving. Your draft is still here.');
      return false;
    });
    return () => registerBeforeLeave?.(null);
  }, [registerBeforeLeave]);

  const clearSubmittedDraft = () => {
    // Notify before navigation unmounts this view; only clear the submitted basis.
    onDraftChange?.('', currentMode, inputVal, draftContext());
    setInputVal('');
  };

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
    if (!inputVal.trim() || isAdaptiveStreaming || currentMode === 'capture' || currentMode === 'ask' || !ready) return;
    setStructuredPreview(null);
    setStatusMsg(null);
    try { await startStream(inputVal.trim(), currentMode, selectedModel?.id); }
    catch (error) { setStatusMsg(`Error: ${String(error)}`); }
  };

  const modelTrigger = useRef<HTMLButtonElement>(null);
  const workflowTrigger = useRef<HTMLButtonElement>(null);
  const sourcesTrigger = useRef<HTMLButtonElement>(null);
  const closePopover = (restoreFocus = true) => {
    const trigger = openControl === 'workflow' ? workflowTrigger : openControl === 'model' ? modelTrigger : sourcesTrigger;
    setOpenControl(null);
    if (restoreFocus) trigger.current?.focus();
  };
  const inputRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const input = inputRef.current;
    if (!input) return;
    input.style.height = 'auto';
    input.style.height = `${Math.min(input.scrollHeight, 240)}px`;
  }, [inputVal]);

  const modes: { mode: HomeComposerWorkflow; label: string; description: string; icon: LucideIcon }[] = [
    { mode: 'capture', label: 'Capture', description: 'Save your words as a page. No AI needed.', icon: Pencil },
    { mode: 'ask', label: 'Ask', description: 'Answer from saved pages, with evidence.', icon: MessageCircle },
    { mode: 'research', label: 'Research', description: 'Investigate a question and create a sourced page.', icon: Search },
    { mode: 'plan', label: 'Plan', description: 'Turn a goal into a plan you can edit.', icon: BookOpen },
    { mode: 'act', label: 'Draft', description: 'Develop your prompt into a new page.', icon: Zap },
  ].filter(item => !isPublicBeta() || item.mode === 'capture') as typeof modes;
  const activeWorkflow = modes.find(item => item.mode === currentMode) || modes[0];
  const WorkflowIcon = activeWorkflow.icon;
  const usesSavedPages = currentMode === 'ask' || currentMode === 'research';
  const validSourceScope = !usesSavedPages || sourceProjectId === null || projects.some(project => project.id === sourceProjectId);
  const sourceName = sourceProjectId === null ? 'All personal pages' : projects.find(project => project.id === sourceProjectId)?.name || 'Unavailable project';
  const sourceSummary = usesSavedPages ? `${sourceName} · Web ${currentMode === 'research' && webSearchEnabled && !isUnsupported ? 'on' : 'off'}` : 'Your prompt · Web off';
  const selectWorkflow = (mode: HomeComposerWorkflow) => {
    setCurrentMode(mode); setAnswer(null); setStatusMsg(null); resetStream(); closePopover(false); inputRef.current?.focus();
  };
  const stopAnswer = () => {
    ++answerEpoch.current;
    const id = activeAnswer.current; activeAnswer.current = null; setIsLoading(false); setStatusMsg(null);
    if (id) void cancelWorkspaceAnswer(id).catch(() => setStatusMsg('Error: Could not confirm cancellation. Late results will be ignored.'));
  };
  useEffect(() => {
    const reset = () => { ++answerEpoch.current; const id = activeAnswer.current; activeAnswer.current = null; if (id) void cancelWorkspaceAnswer(id).catch(() => {}); setIsLoading(false); setAnswer(null); setInputVal(''); setCurrentMode('capture'); setSourceProjectId(null); setWebSearchEnabled(false); setOpenControl(null); ++draftRevision.current; speechInsertion.current = null; dictationActiveRef.current = false; setDictationActive(false); setDictationEpoch(value => value + 1); };
    window.addEventListener('sthira:vault-reset', reset);
    return () => { ++answerEpoch.current; if (activeAnswer.current) void cancelWorkspaceAnswer(activeAnswer.current).catch(() => {}); activeAnswer.current = null; window.removeEventListener('sthira:vault-reset', reset); };
  }, []);

  // Fetch catalog on mount or refresh
  const loadCatalog = async () => {
    try {
      const cat = (await getProviderCatalog()) || [];
      setCatalog(cat);
      // If no selected model or currently selected model is no longer present, pick default
      setSelectedModel((current) => {
        const restored = sessionModels.current[currentMode];
        if (restored) return cat.filter(provider => provider.is_enabled).flatMap(provider => provider.models).find(model => model.id === restored && model.is_enabled) || null;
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

  const workflowId = currentMode === 'act' ? 'draft' : currentMode === 'ask' ? 'chat' : currentMode;
  const workflowEnabled = currentMode === 'capture' || (!workflows.loading && !workflows.error && workflows.settings[workflowId as 'research' | 'plan' | 'draft' | 'chat'].enabled);
  const ready = currentMode === 'capture' || (workflowEnabled && !!selectedModel && validSourceScope && (currentMode !== 'ask' || Array.from(inputVal.trim()).length <= 2000));
  useEffect(() => {
    if (currentMode === 'capture') return;
    const models = catalog.filter(provider => provider.is_enabled).flatMap(provider => provider.models.filter(model => model.is_enabled));
    const preference = workflows.settings[currentMode === 'act' ? 'draft' : currentMode === 'ask' ? 'chat' : currentMode];
    const id = sessionModels.current[currentMode] || preference.model_id;
    setSelectedModel((id ? models.find(model => model.id === id) : models.find(model => model.is_default)) || null);
  }, [currentMode, catalog, workflows.settings]);

  // Tab follows ordinary focus order; selection never submits the input.
  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Escape') { e.preventDefault(); workflowTrigger.current?.focus(); }
    else if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void handleRoute(); }
  };

  const handleRoute = async (e?: React.FormEvent, explicitMode?: OperationalMode) => {
    if (e) e.preventDefault();
    const trimmed = inputVal.trim();
    if (!trimmed || isLoading || isAdaptiveStreaming || dictationActive) return;

    const modeToRun = explicitMode || currentMode;
    if (modeToRun !== 'capture' && (workflows.loading || workflows.error || !workflows.settings[modeToRun === 'act' ? 'draft' : modeToRun === 'ask' ? 'chat' : modeToRun].enabled || !selectedModel)) { openWorkflowSettings(); return; }

    if (!validSourceScope) { setStatusMsg('Error: The selected source project is unavailable. Choose a source scope before continuing.'); return; }
    if (modeToRun === 'ask') {
      if (isPublicBeta()) return;
      if (Array.from(trimmed).length > 2000) { setStatusMsg('Error: Ask accepts questions up to 2,000 characters. Your text is still here.'); return; }
      const id = `workspace-answer:${crypto.randomUUID()}`, generation = ++answerEpoch.current;
      activeAnswer.current = id; setIsLoading(true); setStatusMsg(null); setAnswer(null); setOpenControl(null);
      try { const result = await askWorkspace(trimmed, selectedModel!.id, id, sourceProjectId); if (generation === answerEpoch.current) setAnswer(result); }
      catch (error) { if (generation === answerEpoch.current) setStatusMsg(`Error: ${String(error)}`); }
      finally { if (generation === answerEpoch.current) { activeAnswer.current = null; setIsLoading(false); } }
      return;
    }
    setOpenControl(null);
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

        clearSubmittedDraft();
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
          null, null, selectedModel?.id, sourceProjectId
        );
        if (!result) throw new Error('Research failed. Your original prompt is still here.');
        clearSubmittedDraft();
        if (onRefresh) onRefresh();
      } else if (modeToRun === 'plan' && onStartPlan) {
        // Phase 20: Plan creates a `Plan: <Goal>` draft and streams tokens into it.
        setStatusMsg('Planning...');
        const result = await onStartPlan(trimmed, null, null, selectedModel?.id);
        if (!result) throw new Error('Planning failed. Your original prompt is still here.');
        clearSubmittedDraft();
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

        clearSubmittedDraft();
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
      clearSubmittedDraft();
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

  const modelChipLabel = selectedModel
    ? selectedModel.display_name.trim() || selectedModel.model_identifier.trim()
    : 'Select a model';

  return (
    <div className="home-composer">
      <div className="universal-input-card">
      <form onSubmit={handleRoute} className="universal-entry" aria-label="Capture or ask">
        <label htmlFor="home-universal-input" className="sr-only">Your thought or question</label>
        <textarea id="home-universal-input" ref={inputRef} rows={2} value={inputVal} disabled={isLoading || isAdaptiveStreaming}
          onChange={event => { ++draftRevision.current; setInputVal(event.target.value); setAnswer(null); }} onKeyDown={handleKeyDown}
          placeholder={currentMode === 'capture' ? 'Save a thought in your own words…' : currentMode === 'ask' ? 'What would you like to know from your saved pages?' : currentMode === 'research' ? 'What would you like to investigate?' : currentMode === 'plan' ? 'What would you like to achieve?' : 'What would you like to draft?'} aria-describedby="universal-key-hint" />
        <div className="universal-controls">
          <div className="universal-control-group">
            {isPublicBeta() ? <span className="composer-capture-label"><Pencil size={16} aria-hidden="true" />Capture</span> : <button ref={workflowTrigger} type="button" className="composer-control composer-workflow" aria-label={`Workflow: ${activeWorkflow.label}`} aria-haspopup="menu" aria-expanded={openControl === 'workflow'} aria-controls={openControl === 'workflow' ? 'home-workflow-menu' : undefined} disabled={isLoading || isAdaptiveStreaming}
              onClick={() => setOpenControl(openControl === 'workflow' ? null : 'workflow')} onKeyDown={event => { if (event.key === 'ArrowDown') { event.preventDefault(); setOpenControl('workflow'); } }}><WorkflowIcon size={16} aria-hidden="true" /><span>{activeWorkflow.label}</span><ChevronDown size={14} aria-hidden="true" /></button>}
            {currentMode !== 'capture' && <>
              <button ref={modelTrigger} type="button" data-testid="home-model-selector" className="composer-control universal-model-trigger" aria-label={selectedModel ? `Choose model: ${modelChipLabel}` : 'Select a model'} aria-haspopup="dialog" aria-expanded={openControl === 'model'} disabled={isLoading || isAdaptiveStreaming}
                onClick={() => { void loadCatalog(); setOpenControl(openControl === 'model' ? null : 'model'); }}><Cpu size={16} aria-hidden="true" /><span>{modelChipLabel}</span><ChevronDown size={14} aria-hidden="true" /></button>
              <button ref={sourcesTrigger} type="button" className="composer-control composer-sources" aria-label={`Sources: ${sourceSummary}`} aria-haspopup="dialog" aria-expanded={openControl === 'sources'} disabled={isLoading || isAdaptiveStreaming}
                onClick={() => setOpenControl(openControl === 'sources' ? null : 'sources')}><SlidersHorizontal size={16} aria-hidden="true" /><span>Sources</span><small className="composer-source-scope">{usesSavedPages ? sourceName : 'Your prompt'}</small><small className="composer-web-status">Web {currentMode === 'research' && webSearchEnabled && !isUnsupported ? 'on' : 'off'}</small><ChevronDown size={14} aria-hidden="true" /></button>
            </>}
          </div>
          <div className="universal-submit-actions">
          {floatingDictationEnabled() && <HomeDictation key={dictationEpoch} feedbackTarget={dictationTarget} disabled={isLoading || isAdaptiveStreaming}
            beforeStart={() => {
              const input = inputRef.current;
              if (!input || input.disabled) throw new Error('The draft is unavailable. Your transcript is still here.');
              speechInsertion.current = {text: input.value, revision: draftRevision.current, start: input.selectionEnd, end: input.selectionEnd};
              setOpenControl(null);
            }}
            onActive={active => { dictationActiveRef.current = active; setDictationActive(active); if (!active) setStatusMsg(value => value?.startsWith('Finish or cancel dictation before leaving.') ? null : value); }}
            onInsert={text => {
              const input = inputRef.current, basis = speechInsertion.current;
              if (!input || input.disabled || !basis) throw new Error('The draft is unavailable. Your transcript is still here.');
              if (draftRevision.current !== basis.revision || input.value !== basis.text) throw new Error('Your draft changed. Choose a position and use the current cursor before inserting. Both drafts are still here.');
              const left = basis.text.slice(0, basis.start), right = basis.text.slice(basis.end);
              const before = left && !/\s$/.test(left) && !/^[\s,.!?;:)}\]]/.test(text) ? ' ' : '';
              const after = right && !/^\s/.test(right) && !/\s$/.test(text) && !/^[,.!?;:)}\]]/.test(right) ? ' ' : '';
              const inserted = before + text + after;
              const next = left + inserted + right;
              const insertionRevision = ++draftRevision.current; setInputVal(next); setAnswer(null);
              requestAnimationFrame(() => { if (inputRef.current === input && draftRevision.current === insertionRevision && input.value === next) input.setSelectionRange(basis.start + inserted.length, basis.start + inserted.length); });
            }}/>}
          {currentMode === 'ask' && isLoading ? <button type="button" className="universal-submit" aria-label="Stop answering" onClick={stopAnswer}><Square size={17} aria-hidden="true" /></button> : <button type="submit" disabled={!ready || isLoading || isAdaptiveStreaming || dictationActive || !inputVal.trim()} aria-label="Submit input" title={currentMode === 'capture' ? 'Save page' : currentMode === 'ask' ? 'Ask saved pages' : `Start ${activeWorkflow.label.toLowerCase()}`} className="universal-submit">{showSubmitSpinner ? <LoaderCircle size={20} className="animate-spin" /> : <ArrowUp size={20} />}</button>}
          </div>
        </div>
      </form>
      {floatingDictationEnabled() && <div className="home-dictation-feedback" ref={setDictationTarget}/>}
      </div>
      <p id="universal-key-hint" className="composer-key-hint">{currentMode === 'capture' ? 'Enter to save' : 'Enter to start'}<span>Shift Enter for a new line</span></p>
      {currentMode !== 'capture' && !ready && <p className="workflow-setup-notice" role="status">{!validSourceScope ? 'The selected source project is unavailable. Choose another scope in Sources.' : currentMode === 'ask' && Array.from(inputVal.trim()).length > 2000 ? 'Ask accepts questions up to 2,000 characters. Your text is still here.' : workflows.loading ? 'Loading workflow settings…' : workflows.error ? 'Workflow settings are unavailable.' : !workflowEnabled ? 'Enable this workflow in Settings to continue.' : 'Choose an available model in Settings to continue.'} {validSourceScope && !(currentMode === 'ask' && Array.from(inputVal.trim()).length > 2000) && <button type="button" onClick={openWorkflowSettings}>Open Settings</button>}</p>}
      {openControl === 'workflow' && <ComposerPopover id="home-workflow-menu" label="Choose a workflow" anchor={workflowTrigger} onClose={closePopover} menu>
        {modes.map(({mode, label, description, icon: Icon}) => <button key={mode} type="button" role="menuitemradio" aria-checked={currentMode === mode} data-testid={`mode-btn-${mode}`} className="composer-workflow-option" onClick={() => selectWorkflow(mode)}><Icon size={17} aria-hidden="true" /><span><strong>{label}</strong><small>{description}</small></span>{currentMode === mode && <Check size={16} aria-hidden="true" />}</button>)}
      </ComposerPopover>}
      {openControl === 'model' && <ComposerPopover id="home-model-options" label="Available models" anchor={modelTrigger} onClose={closePopover} wide>
        <div className="universal-model-heading">Model for this session<span>{modelChipLabel}</span></div>
        {catalog.length === 0 && <p className="universal-model-empty">No models configured. Capture works without a model.</p>}
        {catalog.map(provider => <div key={provider.id} className="universal-provider-group"><p>{provider.display_name}</p>
          {(!provider.is_enabled || !provider.models.some(model => model.is_enabled)) ? <span className="universal-model-empty">No enabled models</span> : provider.models.filter(model => model.is_enabled).map(model => <button type="button" key={model.id} aria-pressed={selectedModel?.id === model.id} onClick={() => { sessionModels.current[currentMode] = model.id; setSelectedModel(model); setAnswer(null); closePopover(); }}><span className="universal-model-name"><span>{model.display_name || model.model_identifier}</span><small>{model.model_identifier}</small></span><WebSearchCapabilityBadge capability={model.web_search_capability} />{selectedModel?.id === model.id && <Check size={16} />}</button>)}
        </div>)}
        {(currentMode === 'plan' || currentMode === 'research') && <details className="composer-preview"><summary>Optional model preview</summary><p>Uses your prompt only. Run Research to apply the Sources settings.</p><button type="button" onClick={handleLiveAdaptiveStream} disabled={!ready || isLoading || isAdaptiveStreaming || !inputVal.trim()} className="universal-live"><Sparkles size={15} />{isAdaptiveStreaming ? 'Streaming…' : 'Live Stream'}</button></details>}
        {onOpenSettings && <button type="button" className="universal-manage-models" onClick={() => { closePopover(false); onOpenSettings(); }}>Connect Providers &amp; Fetch Models <Plus size={16} /></button>}
      </ComposerPopover>}
      {openControl === 'sources' && <ComposerPopover id="home-sources-menu" label="Sources" anchor={sourcesTrigger} onClose={closePopover}>
        <div className="composer-source-settings"><h3>Sources</h3>
          {usesSavedPages ? <><label>Saved-page scope<select aria-label="Saved-page scope" value={sourceProjectId ?? ''} onChange={event => { setSourceProjectId(event.target.value || null); setAnswer(null); }}><option value="">All personal pages</option>{!validSourceScope && <option value={sourceProjectId!}>Unavailable project</option>}{projects.map(project => <option key={project.id} value={project.id}>{project.name}</option>)}</select></label>
            {currentMode === 'research' ? <><label className="composer-web-toggle"><span><Globe size={16} aria-hidden="true" />Web access</span><input type="checkbox" aria-label="Web access" data-testid="toggle-web-search" checked={webSearchEnabled && !isUnsupported} disabled={isUnsupported} onChange={event => setWebSearchEnabled(event.target.checked)} /></label>{isUnsupported && <p>This model is marked as unavailable for web research. Choose another model to enable web access.</p>}<p>With web access on, Research uses web sources. The saved-page scope applies when web is off or retrieval falls back to local pages. Only search terms go to the search provider; retrieved context goes to the selected model.</p></> : <p>Saved personal pages only. Web access is off. Relevant excerpts go to your selected model; no page is created.</p>}
          </> : <p>{activeWorkflow.label} uses your prompt only. No saved pages or web sources are read.</p>}
        </div>
      </ComposerPopover>}
      {currentMode === 'ask' && isLoading && <p role="status" className="composer-answer-status">Retrieving saved evidence and answering with {modelChipLabel}…</p>}
      {answer && <WorkspaceAnswerResult answer={answer} onOpenArtifact={id => onOpenArtifact?.(id, null)} />}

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
        <div className="sthira-motion-popover mt-4 pt-4 border-t border-sthira-border bg-sthira-canvas p-6 rounded-b-2xl space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <span className="px-2 py-0.5 rounded bg-sthira-primary text-sthira-on-primary text-[10px] font-bold uppercase tracking-wider">
                {structuredPreview.mode} Mode
              </span>
              <span className="text-xs font-semibold text-sthira-text">
                {structuredPreview.summary}
              </span>
            </div>
            <button
              type="button"
              onClick={() => setStructuredPreview(null)}
              className="text-sthira-text-muted hover:text-sthira-text p-1 rounded-lg hover:bg-sthira-surface-muted transition-colors"
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          {/* Identified Phases */}
          {structuredPreview.identified_phases.length > 0 && (
            <div>
              <div className="text-[11px] font-bold uppercase tracking-wider text-sthira-text-muted mb-1.5 flex items-center gap-1">
                <Layers className="w-3.5 h-3.5 text-sthira-text" />
                Deconstructed Phases &amp; Milestones
              </div>
              <ul className="space-y-1 bg-sthira-surface border border-sthira-border rounded-xl p-3 text-xs text-sthira-text">
                {structuredPreview.identified_phases.map((phase, idx) => (
                  <li key={idx} className="flex items-start gap-2">
                    <span className="w-4 h-4 rounded-full bg-sthira-surface-muted text-sthira-text font-bold text-[10px] flex items-center justify-center shrink-0 mt-0.5">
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
              <div className="text-[11px] font-bold uppercase tracking-wider text-sthira-text-muted mb-1.5 flex items-center gap-1">
                <HelpCircle className="w-3.5 h-3.5 text-sthira-text" />
                Unresolved Invariants &amp; Open Questions
              </div>
              <ul className="space-y-1 bg-sthira-surface border border-sthira-border rounded-xl p-3 text-xs text-sthira-text-muted">
                {structuredPreview.open_questions.map((q, idx) => (
                  <li key={idx} className="flex items-start gap-1.5">
                    <span className="text-sthira-text font-semibold">•</span>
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
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-sthira-primary text-sthira-on-primary text-xs font-semibold hover:opacity-90 transition-opacity cursor-pointer shadow-xs disabled:opacity-50"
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
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-sthira-surface-muted hover:bg-sthira-surface-muted text-sthira-text text-xs font-medium border border-sthira-border transition-colors cursor-pointer disabled:opacity-50"
              >
                <FileText className="w-3.5 h-3.5" />
                <span>
                  Add Page to Project{' '}
                  {selectedProjectId && projects.find((p) => p.id === selectedProjectId)
                    ? `(${projects.find((p) => p.id === selectedProjectId)?.name})`
                    : ''}
                </span>
                <ChevronDown className="w-3 h-3 text-sthira-text-muted" />
              </button>

              {isAddPageDropdownOpen && (
                <div className="sthira-motion-popover sthira-popover absolute left-0 bottom-full mb-1.5 w-60 bg-sthira-surface border border-sthira-border rounded-xl shadow-xl z-50 p-2 space-y-1" data-placement="top">
                  <div className="text-[10px] font-bold text-sthira-text-muted uppercase tracking-wider px-2 py-0.5">
                    Select Target Project
                  </div>
                  {projects.length === 0 ? (
                    <button
                      type="button"
                      onClick={() => handleAddPageAction('default-active-proj')}
                      className="w-full text-left px-2 py-1.5 rounded-lg text-xs hover:bg-sthira-surface-muted text-sthira-text"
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
                        className="w-full text-left px-2 py-1.5 rounded-lg text-xs hover:bg-sthira-surface-muted text-sthira-text flex items-center justify-between"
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
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-sthira-surface-muted hover:bg-sthira-surface-muted text-sthira-text text-xs font-medium transition-colors cursor-pointer disabled:opacity-50"
            >
              <Bookmark className="w-3.5 h-3.5" />
              <span>Save Standalone Note</span>
            </button>
          </div>
        </div>
      )}

      {/* Legacy/Act Standard Plan Display */}
      {activePlan && (
        <div className="sthira-motion-popover mt-4 pt-4 border-t border-sthira-border bg-sthira-canvas p-6 rounded-b-2xl">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold uppercase tracking-wider text-sthira-text-muted flex items-center gap-1.5">
              <Sparkles className="w-3.5 h-3.5 text-sthira-text" />
              Intent: {activePlan.intent_type.replace('_', ' ')}
            </span>
            <span className="text-xs text-sthira-text-muted">
              Confidence: {Math.round(activePlan.confidence * 100)}%
            </span>
          </div>

          <div className="text-sm text-sthira-text mb-3 leading-relaxed">
            {activePlan.payload?.answer || 'Synthesized plan ready.'}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => {
                setActivePlan(null);
                clearSubmittedDraft();
              }}
              className="px-3 py-1.5 rounded-lg bg-sthira-primary text-sthira-on-primary text-xs font-medium hover:opacity-90 transition-opacity"
            >
              Done
            </button>
          </div>
        </div>
      )}

      {/* Live Live response Preview */}
      {hasStreamOutput && (
        <div className="sthira-motion-popover mt-4 pt-4 border-t border-sthira-border bg-sthira-canvas p-6 rounded-b-2xl space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <span className="px-2 py-0.5 rounded bg-sthira-primary text-sthira-on-primary text-[10px] font-bold uppercase tracking-wider">
                Live response
              </span>
              <span className="text-xs font-semibold text-sthira-text">
                {currentMode.toUpperCase()} STREAM
              </span>
            </div>
            <button
              type="button"
              onClick={resetStream}
              className="text-sthira-text-muted hover:text-sthira-text p-1 rounded-lg hover:bg-sthira-surface-muted transition-colors cursor-pointer"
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
