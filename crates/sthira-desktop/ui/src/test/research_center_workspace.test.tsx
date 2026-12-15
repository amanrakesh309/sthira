import * as conversation from '../api/conversation';
import {startPlanTask} from '../api/planTasks';
import {notifyAgentTasksChanged,type AgentTask} from '../api/workspaceAgent';
vi.mock('../api/planTasks',()=>({startPlanTask:vi.fn()}));
let savedTasks:AgentTask[]=[];
vi.mock('../api/workspaceAgent',async original=>({...await original<typeof import('../api/workspaceAgent')>(),listAgentTasks:vi.fn(async()=>savedTasks)}));
import { editorMarkdown, setEditorMarkdown } from './editor-helpers';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor, act } from '@testing-library/react';
import { App } from '../App';
import * as ipc from '../api/ipc';
import type { ResearchStage, WebResearchResult } from '../types/sthira';

/**
 * Phase 19/20: all research, planning and synthesis must stream and display directly in
 * the full-width center document editor. There is no persistent right-hand drawer.
 *
 * The IPC layer is mocked so the pipeline's stage stream can be driven deterministically.
 * `isTauri: false` makes every other call fall through to the real browser-preview
 * implementations, so the whole app still mounts realistically.
 */
vi.mock('../api/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../api/ipc')>();
  return {
    ...actual,
    isTauri: false,
    getProviderCatalog: vi.fn(async () => [{ id: 'qa-provider', is_enabled: true, models: [{ id: 'qa-model', display_name: 'QA model', model_identifier: 'qa', is_enabled: true, is_default: true }] }]),
    createResearchPage: vi.fn(),
    runResearchIntoPage: vi.fn(),
    createPage: vi.fn(),
    saveArtifact: vi.fn(),
    saveGeneratedArtifact: vi.fn(),
    streamAdaptiveRun: vi.fn(),
    getArtifactContext: vi.fn(),
    // Silence incidental background IPC calls with no bearing on this suite.
    getObjectInstance: vi.fn(async () => null),
    listObjectTypes: vi.fn(async () => []),
    getWorkspaceTree: vi.fn(async () => ({ projects: [], unassociated_pages: [] })),
    getObjectTypeCounts: vi.fn(async () => ({})),
    getSidebarItems: vi.fn(async () => ({ projects: [], notes: [], objects: [] })),
    // The scheduler push subscription opens a real Tauri event channel; stub it so the
    // dashboard never attempts live IPC under jsdom.
    onScheduledTopicReady: vi.fn(async () => () => {}),
  };
});

const RESEARCH_ARTIFACT_ID = 'art-research-nvme';
const PLAN_ARTIFACT_ID = 'art-plan-1';
const QUERY = 'PCIe Gen5 NVMe streaming limits';
const GOAL = 'Ship the Phase 20 center-workspace refactor';

const GROUNDED_MARKDOWN = [
  `# Research: ${QUERY}`,
  '',
  '## Synthesis',
  'PCIe Gen5 NVMe streaming sustains fourteen gigabytes per second [Source 1].',
  '',
  '## Contradictions & Evolution',
  'Older SATA-era assumptions about 550 MB/s ceilings no longer hold.',
  '',
  '## Sources',
  '1. [PCIe Gen5 NVMe Streaming](https://nvme.example.test/pcie-gen5)',
].join('\n');

const RESEARCH_RESULT: WebResearchResult = {
  query: QUERY,
  search_queries_used: [QUERY],
  documents: [],
  findings: [],
  synthesized_markdown: GROUNDED_MARKDOWN,
  mode_used: 'always_search',
  search_status: 'web_search_success', external_sources_count: 1,
  stages: [],
  sources: [],
};

/** Body returned by the mocked `getArtifactContext`, mutated once a run completes. */
let currentBody = `# Research: ${QUERY}\n\n> **Status:** draft — researching…\n`;
let currentArtifactId = RESEARCH_ARTIFACT_ID;
let currentTitle = `Research: ${QUERY}`;

const artifactContext = () => ({
  artifact: {
    id: currentArtifactId,
    artifact_type: 'note',
    authorship: 'external',
    title: currentTitle,
    content_md: currentBody,
    content_hash: 'hash-run-1',
    version: 1,
    is_unfinished_draft: false,
    created_at: Date.now(),
    updated_at: Date.now(),
  },
  epistemic_nodes: [],
  pending_proposals: [],
  project_id: null,
  is_unfinished_draft: false,
});

/** Renders the app and waits for the Home hero to settle. */
const renderApp = async () => {
  render(<App />);
  await waitFor(() => {
    expect(screen.getByText(/Make room to think/i)).toBeInTheDocument();
  });
};


/** Types a prompt into the Universal Input Bar in the given mode and presses Enter. */
const submitFromUniversalInput = async (mode: 'research' | 'plan', text: string) => {
  fireEvent.click(screen.getByRole('button', { name: /^Workflow:/ }));
  fireEvent.click(screen.getByTestId(`mode-btn-${mode}`));
  await waitFor(() => expect(screen.getByTestId('home-model-selector')).toHaveTextContent('QA model'));
  if (mode === 'research') {
    fireEvent.click(screen.getByRole('button', { name: /^Sources:/ }));
    fireEvent.click(screen.getByRole('checkbox', { name: 'Web access' }));
    fireEvent.keyDown(screen.getByRole('checkbox', { name: 'Web access' }), { key: 'Escape' });
  }
  const input = screen.getByRole('textbox', { name: 'Your thought or question' });
  fireEvent.change(input, { target: { value: text } });
  fireEvent.keyDown(input, { key: 'Enter', shiftKey: false });
};


describe('Phase 20: research & plan stream into the full-width center workspace', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    savedTasks=[];
    localStorage.clear();
    currentBody = `# Research: ${QUERY}\n\n> **Status:** draft — researching…\n`;
    currentArtifactId = RESEARCH_ARTIFACT_ID;
    currentTitle = `Research: ${QUERY}`;
    vi.mocked(ipc.getArtifactContext).mockImplementation(async () => artifactContext() as any);
  });

  // ---------------------------------------------------------------------------
  // 1. Research from the Universal Input Bar navigates straight into FocusView
  // ---------------------------------------------------------------------------
  it('submitting a research query opens the artifact in FocusView and streams live, with no side drawer', async () => {
    vi.mocked(ipc.createResearchPage).mockResolvedValue(RESEARCH_ARTIFACT_ID);

    // Hold the run open so the stage stream can be driven by hand.
    let pushStage: ((stage: ResearchStage) => void) | null = null;
    let resolveRun: ((result: WebResearchResult) => void) | null = null;
    vi.mocked(ipc.runResearchIntoPage).mockImplementation(
      async (_artifactId, _query, _mode, onStage) => {
        pushStage = onStage ?? null;
        return await new Promise<WebResearchResult>((resolve) => {
          resolveRun = resolve;
        });
      }
    );

    await renderApp();

    // Nothing has been opened yet, and the removed rail's surfaces are absent.
    expect(screen.queryByTestId('document-run-banner')).not.toBeInTheDocument();
    expect(screen.queryByTestId('research-query-input')).toBeNull();
    expect(screen.queryByTestId('web-search-mode-pill')).toBeNull();

    await submitFromUniversalInput('research', QUERY);

    // 1. A draft artifact was initialised for the query.
    await waitFor(() => {
      expect(ipc.createResearchPage).toHaveBeenCalledWith(QUERY, null);
    });

    // 2. The view transitioned to the center workspace with the new artifact loaded.
    await waitFor(() => {
      expect(screen.getByTestId('document-run-banner')).toBeInTheDocument();
    });
    expect(screen.getByTestId('document-run-banner')).toHaveAttribute(
      'data-run-kind',
      'research'
    );

    // The banner lives INSIDE the full-width center document canvas.
    const banner = screen.getByTestId('document-run-banner');
    expect(screen.getByTestId('editor-canvas')).toContainElement(banner);
    expect(screen.getByTestId('center-workspace').contains(banner)).toBe(true);

    // The pipeline ran against the newly created page.
    expect(ipc.runResearchIntoPage).toHaveBeenCalledWith(
      RESEARCH_ARTIFACT_ID,
      QUERY,
      'always_search',
      expect.any(Function), null, 'qa-model', null
    );

    // 3. Stages stream in live, in order.
    await act(async () => {
      pushStage!({ stage: 'searching', message: `Searching web for "${QUERY}" via SearXNG...` });
    });
    await waitFor(() => {
      expect(screen.getByTestId('document-run-message')).toHaveTextContent('via SearXNG');
    });

    await act(async () => {
      pushStage!({ stage: 'scraped', message: 'Scraped 2 sources...' });
    });
    await waitFor(() => {
      expect(screen.getByTestId('document-run-message')).toHaveTextContent('Scraped 2 sources');
    });

    await act(async () => {
      pushStage!({ stage: 'synthesizing', message: 'Synthesizing research...' });
    });
    await waitFor(() => {
      expect(screen.getByTestId('document-run-message')).toHaveTextContent('Synthesizing research');
    });

    // 4. Completion flips the banner and reloads the body with the grounded document.
    currentBody = GROUNDED_MARKDOWN;
    await act(async () => {
      resolveRun!(RESEARCH_RESULT);
    });

    await waitFor(() => {
      expect(screen.getByTestId('document-run-message')).toHaveTextContent('Research draft ready for review');
    });
    expect(screen.getByTestId('btn-dismiss-document-run')).toBeInTheDocument();

    await waitFor(() => {
      const editor = screen.getByTestId('document-editor') as HTMLElement;
      expect(editorMarkdown(editor)).toContain('## Synthesis');
      expect(editor).toHaveTextContent('Source 1');
    });
  });

  // ---------------------------------------------------------------------------
  // 2. Plan mode streams tokens into the center editor
  // ---------------------------------------------------------------------------
  it('plan mode creates a "Plan: <Goal>" draft and streams tokens into the center editor', async () => {
    currentArtifactId = PLAN_ARTIFACT_ID;
    currentTitle = `Plan: ${GOAL}`;
    currentBody = `# Plan: ${GOAL}\n`;

    vi.mocked(ipc.createPage).mockResolvedValue({
      id: PLAN_ARTIFACT_ID,
      artifact_type: 'note',
      authorship: 'user',
      title: `Plan: ${GOAL}`,
      content_md: '',
      version: 1,
      is_unfinished_draft: true,
      created_at: Date.now(),
      updated_at: Date.now(),
    } as any);
    vi.mocked(ipc.saveArtifact).mockResolvedValue({} as any);

    vi.mocked(startPlanTask).mockImplementation(async()=>{
      savedTasks=[{id:'plan-task',kind:'plan',document_id:PLAN_ARTIFACT_ID,thread_id:'plan-task',parent_run_id:null,project_id:null,goal:GOAL,model_name:'Configured model',provider_name:'Configured connection',status:'running',error:null,updated_at:1,revision:1,preview_md:''}];
      notifyAgentTasksChanged();return {};
    });

    await renderApp();
    await submitFromUniversalInput('plan', GOAL);

    // 1. A `Plan: <Goal>` draft artifact was initialised.
    await waitFor(() => {
      expect(ipc.createPage).toHaveBeenCalledWith(null, `Plan: ${GOAL}`);
    });

    // 2. FocusView mounted; the plan banner is live inside the center canvas.
    await waitFor(() => {
      expect(screen.getByTestId('document-run-banner')).toHaveAttribute('data-run-kind', 'plan');
    });
    expect(
      screen.getByTestId('center-workspace').contains(screen.getByTestId('document-run-banner'))
    ).toBe(true);

    // 3. Tokens render live in the center document canvas as they arrive.
    await act(async () => {
      savedTasks=[{...savedTasks[0],preview_md:'## Phase 1\n',revision:2}];notifyAgentTasksChanged();
    });
    await waitFor(() => {
      expect(screen.getByTestId('document-live-stream')).toHaveTextContent('## Phase 1');
    });

    await act(async () => {
      savedTasks=[{...savedTasks[0],preview_md:'## Phase 1\nShip the shell refactor.',revision:3}];notifyAgentTasksChanged();
    });
    await waitFor(() => {
      expect(screen.getByTestId('document-live-stream')).toHaveTextContent('Ship the shell refactor.');
    });

    // The native worker owns saving; renderer refreshes from its durable task.
    await act(async()=>{savedTasks=[{...savedTasks[0],status:'completed',preview_md:'',revision:4}];notifyAgentTasksChanged();});
    await waitFor(()=>expect(screen.getByTestId('document-run-banner')).toHaveAttribute('data-run-status','done'));
    expect(startPlanTask).toHaveBeenCalledWith(PLAN_ARTIFACT_ID,GOAL,expect.anything(),null,null);
    expect(ipc.saveGeneratedArtifact).not.toHaveBeenCalled();

  });

  it('saves the goal before conversation setup can fail and keeps the composer draft',async()=>{
    const alert=vi.spyOn(window,'alert').mockImplementation(()=>{});
    const setup=vi.spyOn(conversation,'getDocumentConversation').mockRejectedValueOnce(new Error('Conversation setup failed'));
    vi.mocked(ipc.createPage).mockResolvedValue({id:PLAN_ARTIFACT_ID} as any);
    vi.mocked(ipc.saveArtifact).mockResolvedValue({} as any);
    await renderApp();await submitFromUniversalInput('plan',GOAL);
    await waitFor(()=>expect(alert).toHaveBeenCalled());
    expect(ipc.saveArtifact).toHaveBeenCalledWith(PLAN_ARTIFACT_ID,expect.stringContaining(GOAL),expect.any(String),null);
    expect(screen.getByRole('textbox',{name:'Your thought or question'})).toHaveValue(GOAL);
    expect(startPlanTask).not.toHaveBeenCalled();setup.mockRestore();alert.mockRestore();
  });

  // ---------------------------------------------------------------------------
  // 3. Structural: full-width center workspace, no right-hand drawer
  // ---------------------------------------------------------------------------
  it('the center workspace spans full width with no right-rail drawer anywhere', async () => {
    await renderApp();

    const center = screen.getByTestId('center-workspace');
    const sidebar = document.querySelector('aside');

    // The workspace takes all remaining width between the sidebar and the border.
    expect(sidebar).not.toBeNull();
    expect(center.className).toContain('flex-1');
    expect(center.className).toContain('min-w-0');
    // No right-hand margin/padding reserved for a rail.
    expect(center.className).not.toMatch(/\b(mr|pr)-\d/);

    // The workspace sits IMMEDIATELY after the sidebar — nothing is wedged between them.
    expect(sidebar!.nextElementSibling).toBe(center);
    // And nothing drawer-like is rendered to its right.
    expect(center.nextElementSibling?.tagName).not.toBe('ASIDE');

    // The removed rail's surfaces no longer exist anywhere in the shell.
    expect(screen.queryByTestId('research-query-input')).toBeNull();
    expect(screen.queryByTestId('web-search-mode-pill')).toBeNull();
    expect(screen.queryByTestId('panel-web-search-mode-pill')).toBeNull();
  });

  // ---------------------------------------------------------------------------
  // 4. Scheduled Feeds relocated to the Left Sidebar
  // ---------------------------------------------------------------------------
  it('the Left Sidebar routes to the Scheduled Feeds dashboard in the center workspace', async () => {
    await renderApp();

    fireEvent.click(screen.getByTestId('nav-scheduled-feeds'));

    await waitFor(() => {
      expect(screen.getByTestId('scheduled-section-research')).toBeInTheDocument();
    });

    // The dashboard renders inside the full-width center workspace, not a drawer.
    const center = screen.getByTestId('center-workspace');
    expect(center.contains(screen.getByTestId('scheduled-section-research'))).toBe(true);
    expect(screen.getByTestId('scheduled-section-plan')).toBeInTheDocument();
    expect(center.nextElementSibling?.tagName).not.toBe('ASIDE');
  });

  // ---------------------------------------------------------------------------
  // 5. Batch 3 truthful stage banners for partial search & specific failures
  // ---------------------------------------------------------------------------
  it('surfaces partial search coverage warnings and specific failure banners in FocusView', async () => {
    vi.mocked(ipc.createResearchPage).mockResolvedValue(RESEARCH_ARTIFACT_ID);
    const partialWarningMsg =
      'Research complete with partial search coverage (Partial web search coverage: 1 of 3 search queries failed (rate-limited); synthesized from remaining retrieved sources.)';
    vi.mocked(ipc.runResearchIntoPage).mockResolvedValueOnce({
      ...RESEARCH_RESULT,
      search_status: 'web_search_success',
      external_sources_count: 1,
      stages: [
        { stage: 'searching', message: 'Searching web...' },
        { stage: 'scraped', message: 'Scraped 1 source...' },
        {
          stage: 'partial_search_failure',
          message:
            'Partial web search coverage: 1 of 3 search queries failed (rate-limited); synthesized from remaining retrieved sources.',
        },
        { stage: 'synthesizing', message: 'Synthesizing research...' },
        { stage: 'done', message: partialWarningMsg },
      ],
    });

    await renderApp();
    await submitFromUniversalInput('research', QUERY);

    await waitFor(() => {
      expect(screen.getByTestId('document-run-banner')).toHaveAttribute('data-run-status', 'warning');
      expect(screen.getByTestId('document-run-message')).toHaveTextContent(partialWarningMsg);
    });
  });

  it('surfaces specific anti-bot challenge fallback reason rather than generic empty message', async () => {
    vi.mocked(ipc.createResearchPage).mockResolvedValue(RESEARCH_ARTIFACT_ID);
    const challengeMsg =
      '⚠️ Web search blocked by anti-bot challenge on DuckDuckGo; synthesized using local context.';
    vi.mocked(ipc.runResearchIntoPage).mockResolvedValueOnce({
      ...RESEARCH_RESULT,
      mode_used: 'local_vault_only',
      search_status: 'web_search_failed',
      external_sources_count: 0,
      stages: [
        { stage: 'searching', message: challengeMsg },
        { stage: 'done', message: challengeMsg },
      ],
    });

    await renderApp();
    await submitFromUniversalInput('research', QUERY);

    await waitFor(() => {
      expect(screen.getByTestId('document-run-banner')).toHaveAttribute('data-run-status', 'warning');
      expect(screen.getByTestId('document-run-message')).toHaveTextContent(challengeMsg);
    });
  });

  it('keeps a changed Research target as a warning and opens its existing recovered conversation without replacing newer edits', async () => {
    let resolveRun!: (result: WebResearchResult) => void;
    let savedConversation: conversation.Conversation = { mode: 'research', initial_prompt: QUERY, turns: [] };
    const readConversation = vi.spyOn(conversation, 'getDocumentConversation').mockImplementation(async () => savedConversation);
    vi.mocked(ipc.createResearchPage).mockResolvedValue(RESEARCH_ARTIFACT_ID);
    vi.mocked(ipc.runResearchIntoPage).mockImplementation(() => new Promise(resolve => { resolveRun = resolve; }));
    try {
      await renderApp();
      await submitFromUniversalInput('research', QUERY);
      const editor = await screen.findByRole('textbox', { name: 'Document content' });
      setEditorMarkdown(editor, 'My newer research draft must stay here.');
      const readsBeforeCompletion = readConversation.mock.calls.length;
      savedConversation = { ...savedConversation, turns: [{ id: 'recovered-a', user_text: QUERY, reply: 'Recovered result: the evidence supports a smaller trial.', error: null, basis_content_md: 'Old basis', proposed_content_md: 'A recovered research result.', proposal_state: 'pending', change_set_id: null }] };
      await act(async () => resolveRun({ ...RESEARCH_RESULT, stages: [{ stage: 'target_changed', message: 'Your newer draft was kept; the generated result and receipt are in the conversation.' }] }));
      await waitFor(() => expect(screen.getByTestId('document-run-banner')).toHaveAttribute('data-run-status', 'warning'));
      expect(editorMarkdown(editor)).toContain('My newer research draft must stay here.');
      await waitFor(() => expect(readConversation.mock.calls.length).toBeGreaterThan(readsBeforeCompletion));
      fireEvent.click(screen.getByRole('button', { name: 'Open recovered research' }));
      expect(await screen.findByText('Recovered result: the evidence supports a smaller trial.')).toBeVisible();
      expect(screen.getAllByTestId('document-editor')).toHaveLength(1);
      expect(editorMarkdown(editor)).toContain('My newer research draft must stay here.');
      expect(ipc.runResearchIntoPage).toHaveBeenCalledTimes(1);
      expect(ipc.createResearchPage).toHaveBeenCalledTimes(1);
      expect(readConversation).toHaveBeenLastCalledWith(RESEARCH_ARTIFACT_ID);
    } finally {
      readConversation.mockRestore();
    }
  });

});
