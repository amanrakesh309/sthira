import { useCallback, useEffect, useRef, useState } from 'react';
import { ArrowUpRight, ListTodo, Sprout, X } from 'lucide-react';
import { useAgentTasks } from '../context/AgentTasksContext';
import { openAgentTasks } from '../api/workspaceAgent';
import { isPublicBeta } from '../releaseProfile';
import { usePriorityToastActive } from '../utils/motion';

interface CompletionNotice { tasks: { id: string; goal: string; kind: 'review' | 'completed'; plan?: boolean }[] }
interface Props {
  onOpenRun: (runId: string) => void | boolean | Promise<void | boolean>;
  visibleRunId?: string | null;
}
const DISMISS_MS = 6500;
const MAX_PENDING = 50;
const MAX_HISTORY = 256;
const compactGoal = (goal: string) => {
  const text = Array.from(goal.replace(/\s+/g, ' ').trim() || 'Background task');
  return text.slice(0, 90).join('') + (text.length > 90 ? '…' : '');
};

function useModalActive() {
  const check = () => Array.from(document.querySelectorAll<HTMLElement>('[aria-modal="true"], .sthira-exit-ghost[data-kind="backdrop"]'))
    .some(el => el.matches('.sthira-exit-ghost') || !el.closest('[hidden], [aria-hidden="true"]') &&
      getComputedStyle(el).display !== 'none' && getComputedStyle(el).visibility !== 'hidden');
  const [active, setActive] = useState(check);
  useEffect(() => {
    const update = () => setActive(check());
    const observer = new MutationObserver(records => {
      if (records.some(record => record.type === 'attributes' ||
        [...record.addedNodes, ...record.removedNodes].some(node =>
          node instanceof Element && (node.matches('[aria-modal], .sthira-exit-ghost') || node.querySelector('[aria-modal], .sthira-exit-ghost'))))) update();
    });
    observer.observe(document.body, {childList: true, subtree: true, attributes: true,
      attributeFilter: ['aria-modal', 'aria-hidden', 'hidden']});
    update();
    return () => observer.disconnect();
  }, []);
  return active;
}

export function AgentCompletionNotice({ onOpenRun, visibleRunId }: Props) {
  const { tasks, loading, error } = useAgentTasks();
  const priorityToastActive = usePriorityToastActive();
  const modalActive = useModalActive();
  const [notice, setNotice] = useState<CompletionNotice | null>(null);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const [opening, setOpening] = useState(false);
  const [actionError, setActionError] = useState('');
  const [announcement, setAnnouncement] = useState('');
  const [windowActive, setWindowActive] = useState(() => !document.hidden && document.hasFocus());
  const initialized = useRef(false);
  const history = useRef(new Map<string, { revision: number; announced: boolean }>());
  const pending = useRef<CompletionNotice['tasks']>([]);
  const current = useRef(notice);
  current.current = notice;
  const epoch = useRef(0);
  const announcedKey = useRef('');
  const remaining = useRef(DISMISS_MS);
  const timer = useRef<number | null>(null);
  const started = useRef<number | null>(null);
  const allowed = windowActive && !modalActive && !priorityToastActive && !isPublicBeta();

  const stopTimer = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
    if (started.current !== null) remaining.current = Math.max(0, remaining.current - (performance.now() - started.current));
    started.current = null;
  }, []);
  const advance = useCallback(() => {
    stopTimer();
    remaining.current = DISMISS_MS;
    const next = pending.current.splice(0, MAX_PENDING);
    setNotice(next.length ? { tasks: next } : null);
    setActionError('');
    if (!next.length) { setHovered(false); setFocused(false); }
    setAnnouncement('');
  }, [stopTimer]);

  useEffect(() => {
    const reset = () => {
      epoch.current++; initialized.current = false; history.current.clear(); pending.current = [];
      stopTimer(); remaining.current = DISMISS_MS; current.current = null;
      setNotice(null); setAnnouncement(''); announcedKey.current = '';
      setHovered(false); setFocused(false); setOpening(false); setActionError('');
    };
    const focus = () => setWindowActive(!document.hidden);
    const blur = () => setWindowActive(false);
    const visibility = () => setWindowActive(!document.hidden && document.hasFocus());
    window.addEventListener('sthira:vault-reset', reset);
    window.addEventListener('focus', focus); window.addEventListener('blur', blur);
    document.addEventListener('visibilitychange', visibility);
    return () => {
      epoch.current++; stopTimer();
      window.removeEventListener('sthira:vault-reset', reset);
      window.removeEventListener('focus', focus); window.removeEventListener('blur', blur);
      document.removeEventListener('visibilitychange', visibility);
    };
  }, [stopTimer]);

  useEffect(() => {
    if (isPublicBeta() || loading || error) return;
    const fresh: CompletionNotice['tasks'] = [];
    const invalid = new Set<string>();
    for (const task of tasks) {
      if(task.kind==='retrieval')continue;
      const previous = history.current.get(task.id);
      if (previous && task.revision < previous.revision) continue;
      const ready = task.status === 'review' || task.status === 'completed';
      const announced = previous?.announced || (!initialized.current && ready) || (ready && task.id === visibleRunId);
      // Keep records present in the latest native snapshot when pruning old history.
      history.current.delete(task.id);
      history.current.set(task.id, { revision: task.revision, announced: !!announced || ready });
      if (['failed','cancelled','interrupted'].includes(task.status) || task.status === 'completed' && previous?.announced &&
        [...(current.current?.tasks || []),...pending.current].some(item => item.id === task.id && item.kind === 'review')) invalid.add(task.id);
      if (initialized.current && ready && !announced) {
        fresh.push({ id: task.id, goal: compactGoal(task.goal), kind: task.status as 'review' | 'completed', plan: task.kind === 'plan' });
      }
    }
    initialized.current = true;
    // Bound session bookkeeping. Active/recent records remain available from the task center.
    while (history.current.size > MAX_HISTORY) history.current.delete(history.current.keys().next().value!);
    pending.current = pending.current.filter(task => !invalid.has(task.id) && task.id !== visibleRunId);
    const shown = current.current?.tasks.filter(task => !invalid.has(task.id) && task.id !== visibleRunId) || [];
    if (current.current && shown.length !== current.current.tasks.length) {
      stopTimer(); remaining.current = DISMISS_MS;
      setNotice(shown.length ? {tasks: shown} : pending.current.length ? {tasks: pending.current.splice(0)} : null);
    }
    if (fresh.length) {
      if (!current.current || shown.length === 0) {
        stopTimer(); remaining.current = DISMISS_MS;
        setNotice({tasks: [...pending.current.splice(0), ...fresh].slice(0, MAX_PENDING)});
      } else {
        const ids = new Set(pending.current.map(task => task.id));
        pending.current.push(...fresh.filter(task => !ids.has(task.id)));
        pending.current = pending.current.slice(0, MAX_PENDING);
      }
    }
  }, [tasks, loading, error, visibleRunId, stopTimer]);

  useEffect(() => {
    if (!allowed) { setHovered(false); setFocused(false); }
  }, [allowed]);
  useEffect(() => {
    if (!notice || !allowed || hovered || focused || opening) { stopTimer(); return; }
    if (remaining.current <= 0) { advance(); return; }
    started.current = performance.now();
    timer.current = window.setTimeout(advance, remaining.current);
    return stopTimer;
  }, [notice, allowed, hovered, focused, opening, advance, stopTimer]);

  const first = notice?.tasks[0];
  const multiple = !!notice && notice.tasks.length > 1;
  const status = multiple ? notice!.tasks.length + ' tasks have updates' :
    first?.kind === 'review' ? 'Ready for review' : first?.plan ? 'Plan finished' : 'Agent finished';
  const key = notice?.tasks.map(task => task.id).join(':') || '';
  useEffect(() => {
    if (!allowed || !key || key === announcedKey.current) return;
    announcedKey.current = key;
    setAnnouncement(status + (multiple ? '' : ': ' + first!.goal));
  }, [allowed, key, status, multiple, first]);

  const open = async () => {
    if (!first || opening) return;
    const generation = epoch.current; setOpening(true); setActionError('');
    try {
      if (multiple) { openAgentTasks(); advance(); }
      else if (await onOpenRun(first.id) !== false) {
        if (generation === epoch.current) advance();
      } else if (generation === epoch.current) setActionError('Save or cancel your current edits before opening this task.');
    } catch {
      if (generation === epoch.current) setActionError('Couldn’t open the task. It remains available in Agent tasks.');
    } finally { if (generation === epoch.current) setOpening(false); }
  };
  if (isPublicBeta()) return null;
  return <>
    <div className="sr-only" role="status" aria-live="polite" aria-atomic="true">{announcement}</div>
    {allowed && notice && first && <aside data-testid="agent-completion-notice"
      data-kind={multiple ? 'batch' : first.kind} aria-label={status} className="sthira-completion-notice"
      onMouseEnter={() => setHovered(true)} onMouseLeave={() => setHovered(false)}
      onFocusCapture={() => setFocused(true)}
      onBlurCapture={event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setFocused(false); }}>
      <div className="sthira-completion-mark" aria-hidden="true">
        {multiple ? <ListTodo size={18}/> : first.kind === 'review' ? <Sprout size={18}/> :
          <svg width="18" height="18" viewBox="0 0 18 18" fill="none"><path className="sthira-completion-check-path" d="M4 9.5L7.4 12.8L14.2 5.6" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"/></svg>}
      </div>
      <div className="sthira-completion-copy">
        <div className="sthira-completion-status">{status}</div>
        {!multiple && <p className="sthira-completion-goal">{first.goal}</p>}
        {actionError && <p className="sthira-completion-goal">{actionError}</p>}
        <div className="sthira-completion-actions"><button type="button" className="sthira-completion-cta"
          disabled={opening} onClick={() => void open()}>{multiple ? 'View tasks' : first.kind === 'review' ? 'Review' : 'View task'}<ArrowUpRight size={13} aria-hidden="true"/></button></div>
      </div>
      <button type="button" className="sthira-completion-close" aria-label="Dismiss notification" onClick={advance}><X size={14} aria-hidden="true"/></button>
    </aside>}
  </>;
}
