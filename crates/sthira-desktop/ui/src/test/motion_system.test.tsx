import { HomeLayoutSettings } from '../components/HomeLayoutSettings';
import { useRef, useState } from 'react';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AgentCompletionNotice } from '../components/AgentCompletionNotice';
import { HomeView } from '../components/HomeView';
import { SearchModal } from '../components/SearchModal';
import { UndoToast } from '../components/UndoToast';
import { AgentTasksProvider } from '../context/AgentTasksContext';
import { useAnchoredPopover } from '../hooks/useAnchoredPopover';
import {
  defaultHomeLayout,
  type HomeBlockView,
  type HomeLayout,
  type HomeLayoutView,
} from '../api/homeLayout';
import type { AgentTask } from '../api/workspaceAgent';
import {
  animateFlipGroup,
  clearAllExitGhosts,
  prefersReducedMotion,
  spawnExitGhost,
  useDelayedPending,
  useOverlayExitGhost,
  usePrefersReducedMotion,
} from '../utils/motion';

const mocks = vi.hoisted(() => ({
  getHomeLayout: vi.fn(),
  saveHomeLayout: vi.fn(),
  searchTargets: vi.fn(),
  listObjectTypes: vi.fn(),
  getObjectTypeCounts: vi.fn(),
  searchAll: vi.fn(),
  listAgentTasks: vi.fn(),
}));

vi.mock('../api/homeLayout', async (original) => ({
  ...(await original<typeof import('../api/homeLayout')>()),
  getHomeLayout: mocks.getHomeLayout,
  saveHomeLayout: mocks.saveHomeLayout,
}));

vi.mock('../api/connections', () => ({
  searchConnectionTargets: mocks.searchTargets,
}));

vi.mock('../api/ipc', () => ({
  isTauri: true,
  getProviderCatalog: vi.fn().mockResolvedValue([]),
  createPage: vi.fn(),
  saveArtifact: vi.fn(),
  executePlanAction: vi.fn(),
  streamAdaptiveRun: vi.fn(),
  listObjectTypes: mocks.listObjectTypes,
  getObjectTypeCounts: mocks.getObjectTypeCounts,
  searchAll: mocks.searchAll,
}));

vi.mock('../api/workspaceAgent', async (original) => ({
  ...(await original<typeof import('../api/workspaceAgent')>()),
  listAgentTasks: mocks.listAgentTasks,
}));

function installMatchMedia(initialReduced: boolean) {
  let matches = initialReduced;
  const listeners = new Set<(event: MediaQueryListEvent) => void>();

  const mql = {
    get matches() {
      return matches;
    },
    media: '(prefers-reduced-motion: reduce)',
    onchange: null,
    addEventListener: (_type: string, cb: (event: MediaQueryListEvent) => void) => {
      listeners.add(cb);
    },
    removeEventListener: (_type: string, cb: (event: MediaQueryListEvent) => void) => {
      listeners.delete(cb);
    },
    addListener: () => {},
    removeListener: () => {},
    dispatchEvent: () => true,
  } as unknown as MediaQueryList;

  Object.defineProperty(window, 'matchMedia', {
    configurable: true,
    writable: true,
    value: vi.fn().mockImplementation(() => mql),
  });

  return (nextReduced: boolean) => {
    matches = nextReduced;
    const event = { matches: nextReduced, media: mql.media } as MediaQueryListEvent;
    for (const cb of listeners) cb(event);
  };
}

function makeTask(
  id: string,
  status: AgentTask['status'],
  revision = 1,
  goal = 'Summarize recent notes',
): AgentTask {
  return {
    id,
    thread_id: `thread-${id}`,
    parent_run_id: null,
    goal,
    project_id: null,
    document_id: null,
    model_name: 'Local Test',
    provider_name: 'Ollama',
    status,
    error: null,
    updated_at: 1000 + revision,
    revision,
  };
}

function resolveHomeBlocks(layout: HomeLayout): HomeBlockView[] {
  const out: HomeBlockView[] = [];
  for (const row of layout.rows) {
    for (const block of row.blocks) {
      if (block.kind === 'object_list') {
        out.push({
          id: block.id,
          kind: 'object_list',
          available: true,
          type_name: 'Book',
          object_icon: '📚',
          total_count: 1,
          items: [
            {
              artifact_id: 'book-1',
              title: 'Motion study',
              project_id: null,
              meta: null,
              updated_at: 2000,
            },
          ],
        });
      }
    }
  }
  return out;
}

describe('Shared motion primitives and interactions', () => {
  let storedHome: HomeLayoutView;
  let storedTasks: AgentTask[];
  let emitAgentTasksChanged: () => Promise<void>;

  beforeEach(async () => {
    vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '');
    vi.clearAllMocks();
    clearAllExitGhosts();
    installMatchMedia(false);
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => false });
    vi.spyOn(document, 'hasFocus').mockReturnValue(true);

    storedTasks = [];
    mocks.listAgentTasks.mockImplementation(async () => storedTasks.map((t) => ({ ...t })));

    const agentMod = await import('../api/workspaceAgent');
    emitAgentTasksChanged = async () => {
      await act(async () => {
        agentMod.notifyAgentTasksChanged();
        await Promise.resolve();
      });
    };

    storedHome = {
      vault_id: 'qa-vault',
      state: { revision: 0, layout: defaultHomeLayout() },
      blocks: [],
    };
    mocks.getHomeLayout.mockImplementation(async () => structuredClone(storedHome));
    mocks.listObjectTypes.mockResolvedValue([
      {
        id: 'book',
        display_name: 'Book',
        icon: '📚',
        color: '#BE8B41',
        schema: [],
        is_system: false,
        created_at: 1000,
      },
    ]);
    mocks.getObjectTypeCounts.mockResolvedValue({ book: 1 });
    mocks.searchTargets.mockResolvedValue([]);
    mocks.searchAll.mockResolvedValue([]);
    mocks.saveHomeLayout.mockImplementation(
      async (vault: string, revision: number, layout: HomeLayout) => {
        storedHome = {
          vault_id: vault,
          state: { revision: revision + 1, layout: structuredClone(layout) },
          blocks: resolveHomeBlocks(layout),
        };
        return structuredClone(storedHome);
      },
    );
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllEnvs();
    vi.restoreAllMocks();
    clearAllExitGhosts();
    delete (window as unknown as { matchMedia?: unknown }).matchMedia;
  });

  it('tracks prefers-reduced-motion changes and suppresses exit ghosts & FLIP transforms when enabled', () => {
    const updateMedia = installMatchMedia(false);
    function Probe() {
      const reduced = usePrefersReducedMotion();
      return <span data-testid="reduced-state">{reduced ? 'yes' : 'no'}</span>;
    }

    render(<Probe />);
    expect(prefersReducedMotion()).toBe(false);
    expect(screen.getByTestId('reduced-state')).toHaveTextContent('no');

    act(() => updateMedia(true));
    expect(prefersReducedMotion()).toBe(true);
    expect(screen.getByTestId('reduced-state')).toHaveTextContent('yes');

    spawnExitGhost(new DOMRect(10, 10, 120, 80), 'dialog', { key: 'reduced-dialog' });
    expect(document.querySelectorAll('.sthira-exit-ghost')).toHaveLength(0);

    const container = document.createElement('div');
    const item = document.createElement('div');
    item.setAttribute('data-flip-id', 'block-a');
    item.getBoundingClientRect = () => new DOMRect(0, 100, 100, 40);
    container.appendChild(item);
    const cleanup = animateFlipGroup(
      container,
      '[data-flip-id]',
      'data-flip-id',
      new Map([['block-a', new DOMRect(0, 0, 100, 40)]]),
    );
    expect(item.style.transform).toBe('');
    cleanup();
  });

  it('spawns bounded aria-hidden exit ghosts on overlay close without keeping stale interactive DOM', () => {
    function OverlayHarness({ open }: { open: boolean }) {
      const panelRef = useRef<HTMLDivElement | null>(null);
      useOverlayExitGhost(open, panelRef, 'dialog', 'test-dialog');
      if (!open) return null;
      return (
        <div ref={panelRef} role="dialog" aria-label="Motion test dialog">
          Dialog content
        </div>
      );
    }

    const rectSpy = vi
      .spyOn(HTMLElement.prototype, 'getBoundingClientRect')
      .mockReturnValue(new DOMRect(100, 80, 320, 240));

    const { rerender, unmount } = render(<OverlayHarness open={true} />);
    expect(screen.getByRole('dialog', { name: 'Motion test dialog' })).toBeInTheDocument();

    rerender(<OverlayHarness open={false} />);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    const ghosts = document.querySelectorAll('.sthira-exit-ghost');
    expect(ghosts.length).toBe(1);
    expect(ghosts[0]).toHaveAttribute('data-kind', 'backdrop');
    expect(Array.from(ghosts).every((node) => node.getAttribute('aria-hidden') === 'true')).toBe(
      true,
    );

    // Reopening immediately clears that dialog's exit ghosts.
    rerender(<OverlayHarness open={true} />);
    expect(document.querySelectorAll('.sthira-exit-ghost')).toHaveLength(0);

    // Spawning beyond capacity bounds active ghosts <= 4 and clears on vault reset / unmount.
    for (let i = 0; i < 6; i++) {
      spawnExitGhost(new DOMRect(0, 0, 200, 120), 'popover', { key: `pop-${i}` });
    }
    expect(document.querySelectorAll('.sthira-exit-ghost').length).toBeLessThanOrEqual(4);

    act(() => {
      window.dispatchEvent(new Event('sthira:vault-reset'));
    });
    expect(document.querySelectorAll('.sthira-exit-ghost')).toHaveLength(0);

    unmount();
    rectSpy.mockRestore();
  });

  it('delays pending indicators past 150ms and resets on finish or vault reset', () => {
    vi.useFakeTimers();
    function PendingProbe({ pending }: { pending: boolean }) {
      const show = useDelayedPending(pending, 150);
      return <span data-testid="pending-flag">{show ? 'spinner' : 'idle'}</span>;
    }

    const { rerender } = render(<PendingProbe pending={true} />);
    expect(screen.getByTestId('pending-flag')).toHaveTextContent('idle');

    act(() => {
      vi.advanceTimersByTime(100);
    });
    expect(screen.getByTestId('pending-flag')).toHaveTextContent('idle');

    act(() => {
      vi.advanceTimersByTime(60);
    });
    expect(screen.getByTestId('pending-flag')).toHaveTextContent('spinner');

    act(() => {
      window.dispatchEvent(new Event('sthira:vault-reset'));
    });
    expect(screen.getByTestId('pending-flag')).toHaveTextContent('idle');

    // Fast <150ms cycle never surfaces the delayed spinner.
    rerender(<PendingProbe pending={false} />);
    rerender(<PendingProbe pending={true} />);
    act(() => {
      vi.advanceTimersByTime(80);
    });
    rerender(<PendingProbe pending={false} />);
    expect(screen.getByTestId('pending-flag')).toHaveTextContent('idle');
  });

  it('flips anchored popovers above triggers when near bottom edge of the viewport', () => {
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 600 });
    function PopoverProbe({ open }: { open: boolean }) {
      const triggerRef = useRef<HTMLButtonElement | null>(null);
      const panelRef = useRef<HTMLDivElement | null>(null);
      useAnchoredPopover(open, triggerRef, panelRef, 'popover-v1');
      return (
        <div>
          <button ref={triggerRef} type="button">
            Trigger
          </button>
          {open && (
            <div ref={panelRef} data-testid="anchored-panel">
              Menu
            </div>
          )}
        </div>
      );
    }

    const getRectSpy = vi
      .spyOn(HTMLElement.prototype, 'getBoundingClientRect')
      .mockImplementation(function (this: HTMLElement) {
        if (this.tagName === 'BUTTON') {
          return new DOMRect(40, 560, 100, 32);
        }
        return new DOMRect(0, 0, 180, 160);
      });

    render(<PopoverProbe open={true} />);
    expect(screen.getByTestId('anchored-panel')).toHaveAttribute('data-placement', 'top');
    getRectSpy.mockRestore();
  });

  it('closes SearchModal synchronously on Escape and restores focus cleanly to the opener button', async () => {
    const user = userEvent.setup();
    function SearchHarness() {
      const [open, setOpen] = useState(false);
      const [opener, setOpener] = useState<HTMLButtonElement | null>(null);
      return (
        <div>
          <button
            type="button"
            ref={setOpener}
            onClick={() => setOpen(true)}
          >
            Open Quick Search
          </button>
          <SearchModal
            isOpen={open}
            onClose={() => setOpen(false)}
            onOpenProject={vi.fn()}
            onOpenArtifact={vi.fn()}
            openerElement={opener}
          />
        </div>
      );
    }

    render(<SearchHarness />);
    const openerBtn = screen.getByRole('button', { name: 'Open Quick Search' });
    await user.click(openerBtn);
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toBeInTheDocument();

    await user.keyboard('{Escape}');
    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(openerBtn).toHaveFocus();
    });
  });

  it('preserves Capture textarea text and caret while arranging Home in Settings', async () => {
    const user = userEvent.setup();
    render(
      <HomeView
        homeState={{ projects: [], recent_items: [], loose_captures: [] }}
        onOpenProject={vi.fn()}
        onOpenArtifact={vi.fn()}
        onOpenCanvas={vi.fn()}
        onOpenFlow={vi.fn()}
        onRefresh={vi.fn()}
      />,
    );

    await waitFor(() => expect(mocks.getHomeLayout).toHaveBeenCalled());

    const captureBox = screen.getByLabelText('Your thought or question') as HTMLTextAreaElement;
    await user.type(captureBox, 'Draft thought for motion QA');
    captureBox.setSelectionRange(5, 13);

    render(<HomeLayoutSettings />);
    await screen.findByLabelText('Home title');
    const bar = screen.getByRole('region', { name: 'Home customization controls' });
    await user.click(within(bar).getByRole('button', { name: 'Add section' }));
    const picker = await screen.findByRole('dialog', { name: 'Add to Home' });
    await user.click(within(picker).getByRole('button', { name: /Book/ }));

    // Reorder and combine rows via Two columns & Stack without resetting Capture draft.
    await user.click(screen.getByRole('button', { name: 'Move row 4 up' }));
    const row2Controls = screen.getByRole('region', { name: 'Row 2 arrangement' });
    await user.click(within(row2Controls).getByRole('button', { name: 'Two columns' }));

    const captureAfterMove = screen.getByLabelText(
      'Your thought or question',
    ) as HTMLTextAreaElement;
    expect(captureAfterMove).toBe(captureBox);
    expect(captureAfterMove.value).toBe('Draft thought for motion QA');
    expect(captureAfterMove.selectionStart).toBe(5);
    expect(captureAfterMove.selectionEnd).toBe(13);
  });

  it('emits quiet completion notices once per finished/review run, suppresses historical/failed/duplicate updates, and preserves editor focus', async () => {
    const openRun = vi.fn();
    storedTasks = [
      makeTask('hist-done', 'completed', 2, 'Historical task'),
      makeTask('hist-rev', 'review', 2, 'Historical review'),
      makeTask('task-run', 'running', 1, 'Synthesize notes'),
      makeTask('task-fail', 'running', 1, 'Broken run'),
    ];

    render(
      <AgentTasksProvider>
        <input aria-label="Editor focus anchor" />
        <AgentCompletionNotice onOpenRun={openRun} />
      </AgentTasksProvider>,
    );

    const anchor = screen.getByLabelText('Editor focus anchor');
    anchor.focus();
    await waitFor(() => expect(mocks.listAgentTasks).toHaveBeenCalledTimes(1));

    // Historical tasks on load produce zero notice.
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();

    // Failed/cancelled/interrupted transitions produce zero notice.
    storedTasks = [
      makeTask('hist-done', 'completed', 2, 'Historical task'),
      makeTask('hist-rev', 'review', 2, 'Historical review'),
      makeTask('task-run', 'running', 1, 'Synthesize notes'),
      makeTask('task-fail', 'failed', 2, 'Broken run'),
    ];
    await emitAgentTasksChanged();
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();

    // Transition running -> review announces once and preserves focus in editor.
    storedTasks = [
      makeTask('hist-done', 'completed', 2, 'Historical task'),
      makeTask('hist-rev', 'review', 2, 'Historical review'),
      makeTask('task-run', 'review', 2, 'Synthesize notes'),
    ];
    await emitAgentTasksChanged();

    const notice = await screen.findByTestId('agent-completion-notice');
    expect(notice).toHaveTextContent('Ready for review');
    expect(notice).toHaveTextContent('Synthesize notes');
    expect(anchor).toHaveFocus();

    // Dismissing then receiving a revision-only update or review -> completed does not celebrate twice.
    fireEvent.click(screen.getByRole('button', { name: 'Dismiss notification' }));
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();

    storedTasks = [makeTask('task-run', 'review', 3, 'Synthesize notes')];
    await emitAgentTasksChanged();
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();

    storedTasks = [makeTask('task-run', 'completed', 4, 'Synthesize notes')];
    await emitAgentTasksChanged();
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();

    // Direct running -> completed announces "Agent finished" with "View task".
    storedTasks = [makeTask('task-direct', 'running', 1, 'Organize folder')];
    await emitAgentTasksChanged();
    storedTasks = [makeTask('task-direct', 'completed', 2, 'Organize folder')];
    await emitAgentTasksChanged();

    const completedNotice = await screen.findByTestId('agent-completion-notice');
    expect(completedNotice).toHaveTextContent('Agent finished');
    await act(async () => fireEvent.click(screen.getByRole('button', { name: /View task/i })));
    expect(openRun).toHaveBeenCalledWith('task-direct');
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
  });

  it('pauses notice auto-dismiss on hover, focus, window inactivity, and priority UndoToast, and clears on vault reset', async () => {
    vi.useFakeTimers();
    const onOpenRun = vi.fn();

    function NoticeWithUndo({ showUndo }: { showUndo: boolean }) {
      return (
        <AgentTasksProvider>
          <AgentCompletionNotice onOpenRun={onOpenRun} />
          {showUndo && (
            <UndoToast
              placement="viewport"
              message="Removed card"
              onUndo={vi.fn()}
              onClose={vi.fn()}
            />
          )}
        </AgentTasksProvider>
      );
    }

    storedTasks = [makeTask('task-pause', 'running', 1, 'Background brief')];
    const { rerender } = render(<NoticeWithUndo showUndo={false} />);
    await act(async () => {
      await Promise.resolve();
    });

    storedTasks = [makeTask('task-pause', 'completed', 2, 'Background brief')];
    await emitAgentTasksChanged();
    const notice = screen.getByTestId('agent-completion-notice');

    // Hovering pauses the 6500ms timer.
    fireEvent.mouseEnter(notice);
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(screen.getByTestId('agent-completion-notice')).toBeInTheDocument();
    fireEvent.mouseLeave(notice);

    // Focus inside pauses the timer.
    const viewBtn = screen.getByRole('button', { name: /View task/i });
    fireEvent.focus(viewBtn);
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(screen.getByTestId('agent-completion-notice')).toBeInTheDocument();
    fireEvent.blur(viewBtn);

    // Inactive window pauses the timer.
    act(() => {
      vi.spyOn(document, 'hasFocus').mockReturnValue(false);
      window.dispatchEvent(new Event('blur'));
    });
    act(() => {
      vi.advanceTimersByTime(10000);
    });
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
    act(() => {
      vi.spyOn(document, 'hasFocus').mockReturnValue(true);
      window.dispatchEvent(new Event('focus'));
    });

    // Priority viewport UndoToast hides AgentCompletionNotice while active, then lets it resume.
    rerender(<NoticeWithUndo showUndo={true} />);
    expect(screen.getByTestId('undo-toast')).toBeInTheDocument();
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
    rerender(<NoticeWithUndo showUndo={false} />);
    expect(screen.getByTestId('agent-completion-notice')).toBeInTheDocument();

    // Advancing past remaining dismiss duration auto-dismisses when unpaused.
    act(() => {
      vi.advanceTimersByTime(7000);
    });
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();

    // Vault reset clears history and ignores prior completed tasks after reset.
    storedTasks = [makeTask('new-vault-old-task', 'completed', 3, 'Existing task')];
    act(() => {
      window.dispatchEvent(new Event('sthira:vault-reset'));
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
  });

  it('keeps AgentCompletionNotice suppressed under public-beta builds', async () => {
    vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
    storedTasks = [makeTask('task-beta', 'running', 1, 'Beta task')];
    render(
      <AgentTasksProvider>
        <AgentCompletionNotice onOpenRun={vi.fn()} />
      </AgentTasksProvider>,
    );
    await act(async () => {
      await Promise.resolve();
    });
    storedTasks = [makeTask('task-beta', 'completed', 2, 'Beta task')];
    await emitAgentTasksChanged();
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
  });
  it('names a Plan completion without calling it an agent goal',async()=>{
    vi.useFakeTimers();storedTasks=[{...makeTask('plan','running'),kind:'plan',document_id:'draft'}];
    render(<AgentTasksProvider><AgentCompletionNotice onOpenRun={vi.fn()}/></AgentTasksProvider>);
    await act(async()=>{await Promise.resolve();});
    storedTasks=[{...makeTask('plan','completed',2),kind:'plan',document_id:'draft'}];await emitAgentTasksChanged();
    expect(screen.getByTestId('agent-completion-notice')).toHaveTextContent('Plan finished');
    expect(screen.getByTestId('agent-completion-notice')).not.toHaveTextContent('Agent finished');
  });

  it('coalesces simultaneous completions and preserves a focused notice when later work finishes', async () => {
    vi.useFakeTimers();
    storedTasks=[makeTask('a','running'),makeTask('b','running'),makeTask('c','running')];
    render(<AgentTasksProvider><AgentCompletionNotice onOpenRun={vi.fn()}/></AgentTasksProvider>);
    await act(async()=>{await Promise.resolve();});
    storedTasks=[makeTask('a','completed',2),makeTask('b','review',2),makeTask('c','running')];await emitAgentTasksChanged();
    const notice=screen.getByTestId('agent-completion-notice');expect(notice).toHaveTextContent('2 tasks have updates');
    screen.getByRole('button',{name:'View tasks'}).focus();
    storedTasks=[makeTask('a','completed',2),makeTask('b','review',2),makeTask('c','completed',2,'Third result')];await emitAgentTasksChanged();
    expect(notice).toHaveTextContent('2 tasks have updates');expect(screen.getByRole('button',{name:'View tasks'})).toHaveFocus();
    fireEvent.click(screen.getByRole('button',{name:'Dismiss notification'}));
    expect(screen.getByTestId('agent-completion-notice')).toHaveTextContent('Third result');
    await act(async () => { vi.advanceTimersByTime(7000); });
    expect(screen.getByRole('button', {name: 'View task'})).toHaveFocus();
    expect(screen.getByTestId('agent-completion-notice')).toHaveTextContent('Third result');
  });

  it('defers notifications while a modal is open and does not disclose full goals', async () => {
    const longGoal='Sensitive task '+ 'details '.repeat(100);
    function Harness(){const [open,setOpen]=useState(true);return <AgentTasksProvider><button onClick={()=>setOpen(false)}>Close test modal</button>{open&&<div role="dialog" aria-modal="true">Modal</div>}<AgentCompletionNotice onOpenRun={vi.fn()}/></AgentTasksProvider>;}
    storedTasks=[makeTask('modal-task','running')];render(<Harness/>);await act(async()=>{await Promise.resolve();});
    storedTasks=[makeTask('modal-task','completed',2,longGoal)];await emitAgentTasksChanged();
    expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button',{name:'Close test modal'}));
    await waitFor(()=>expect(screen.getByTestId('agent-completion-notice')).toBeInTheDocument());
    expect(document.body.textContent).not.toContain(longGoal);expect(screen.getByTestId('agent-completion-notice')).toHaveTextContent('…');
  });

  it('preserves a notice when guarded navigation refuses to leave and suppresses a run currently being viewed', async () => {
    const open=vi.fn().mockResolvedValue(false);
    storedTasks=[makeTask('watched','running'),makeTask('background','running')];
    const {rerender}=render(<AgentTasksProvider><AgentCompletionNotice onOpenRun={open} visibleRunId="watched"/></AgentTasksProvider>);
    await act(async()=>{await Promise.resolve();});
    storedTasks=[makeTask('watched','review',2),makeTask('background','running')];await emitAgentTasksChanged();expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
    rerender(<AgentTasksProvider><AgentCompletionNotice onOpenRun={open}/></AgentTasksProvider>);
    storedTasks=[makeTask('watched','review',2),makeTask('background','completed',2)];await emitAgentTasksChanged();
    await act(async()=>fireEvent.click(screen.getByRole('button',{name:'View task'})));
    expect(open).toHaveBeenCalledWith('background');expect(screen.getByTestId('agent-completion-notice')).toHaveTextContent('Save or cancel');
  });

  it('accepts fast tasks between polls and removes a review notice when it no longer needs review', async () => {
    render(<AgentTasksProvider><AgentCompletionNotice onOpenRun={vi.fn()}/></AgentTasksProvider>);await act(async()=>{await Promise.resolve();});
    storedTasks=[makeTask('fast','review',2)];await emitAgentTasksChanged();expect(screen.getByTestId('agent-completion-notice')).toHaveTextContent('Ready for review');
    storedTasks=[makeTask('fast','completed',3)];await emitAgentTasksChanged();expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
  });

  it('ignores stale FLIP frames and unrelated transition events, and cancels active motion when preferences change', () => {
    const updateMedia=installMatchMedia(false);const frames: FrameRequestCallback[]=[];
    vi.spyOn(window,'requestAnimationFrame').mockImplementation(callback=>{frames.push(callback);return frames.length;});vi.spyOn(window,'cancelAnimationFrame').mockImplementation(()=>{});
    const box=document.createElement('div'),item=document.createElement('div');item.dataset.id='item';item.getBoundingClientRect=()=>new DOMRect(0,100,100,40);box.appendChild(item);
    const stopA=animateFlipGroup(box,'[data-id]','data-id',new Map([['item',new DOMRect(0,0,100,40)]]));
    const stopB=animateFlipGroup(box,'[data-id]','data-id',new Map([['item',new DOMRect(0,200,100,40)]]));
    frames[0](0);expect(item.style.transform).toContain('100px');frames[1](0);
    const unrelated=new Event('transitionend',{bubbles:true});Object.defineProperty(unrelated,'propertyName',{value:'opacity'});item.dispatchEvent(unrelated);expect(item.style.transition).toContain('transform');
    act(()=>updateMedia(true));expect(item.style.transition).toBe('');expect(item.style.transform).toBe('');stopA();stopB();
  });

  it('removes active exit fades immediately when reduced motion is enabled', () => {
    const updateMedia=installMatchMedia(false);spawnExitGhost(null,'backdrop',{key:'reduced-change'});expect(document.querySelector('.sthira-exit-ghost')).toBeInTheDocument();
    act(()=>updateMedia(true));expect(document.querySelector('.sthira-exit-ghost')).not.toBeInTheDocument();
  });

  it('does not announce old completed history again after a long session', async () => {
    storedTasks = [makeTask('old-completion', 'completed')];
    render(<AgentTasksProvider><AgentCompletionNotice onOpenRun={vi.fn()} /></AgentTasksProvider>);
    await act(async () => { await Promise.resolve(); });
    for (let batch = 0; batch < 8; batch++) {
      storedTasks = [makeTask('old-completion', 'completed'), ...Array.from({length: 49}, (_, index) =>
        makeTask(`active-${batch}-${index}`, 'running'))];
      await emitAgentTasksChanged();
      expect(screen.queryByTestId('agent-completion-notice')).not.toBeInTheDocument();
    }
  });

});
