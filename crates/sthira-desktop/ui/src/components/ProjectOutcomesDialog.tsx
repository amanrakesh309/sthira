import { useCallback, useEffect, useRef, useState } from 'react';
import { X } from 'lucide-react';
import * as api from '../api/projectOutcomes';
import type { OutcomeKind, OutcomeOptions, OutcomeRun, OutcomeSource, OutcomeSummary } from '../api/projectOutcomes';
import { getProviderCatalog, isTauri } from '../api/ipc';
import { getWorkflowSettings, resolveWorkflowModel, openWorkflowSettings } from '../api/workflowSettings';
import { useDialogFocus } from '../hooks/useDialogFocus';
import { DocumentEditor } from './DocumentEditor';
import { RichDocumentRenderer } from './RichDocumentRenderer';
import './project-outcomes.css';

interface Props {
  open: boolean; projectId: string; projectName: string; onClose: () => void;
  onSaved: () => void; onOpenArtifact: (id: string, projectId: string) => void;
  initialModelId?: string;
  onRunChanged?: (run: OutcomeRun) => void;
  onExported?: (id: string) => void;
  registerBeforeLeave?: (guard: (() => Promise<boolean>) | null) => void;
}
const labels: Record<OutcomeKind, string> = { technical_case_study: 'Technical case study', performance_self_review: 'Performance self-review' };
const defaults: OutcomeOptions = { kind: 'technical_case_study', audience: 'Engineering peers', length: 'standard', tone: 'clear', period_from: null, period_to: null };
const authorLabel = (value: string) => ({ user: 'User-recorded', ai_generated: 'AI-generated', external: 'External source' }[value] || value);
const message = (e: unknown) => e instanceof Error ? e.message : String(e);
export function ProjectOutcomesDialog({ open, projectId, projectName, onClose, onSaved, onOpenArtifact, registerBeforeLeave, initialModelId, onRunChanged, onExported }: Props) {
  const [sources, setSources] = useState<OutcomeSource[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  const [options, setOptions] = useState(defaults);
  const [models, setModels] = useState<{id: string; label: string}[]>([]);
  const [modelId, setModelId] = useState('');
  const [enabled, setEnabled] = useState(false);
  const [history, setHistory] = useState<OutcomeSummary[]>([]);
  const [run, setRun] = useState<OutcomeRun | null>(null);
  const current = useRef<OutcomeRun | null>(null);
  const runObserver = useRef(onRunChanged); runObserver.current = onRunChanged;
  useEffect(() => { if (run) runObserver.current?.(run); }, [run?.id, run?.status]);
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const edits = useRef({ title: '', body: '' });
  const [sourceId, setSourceId] = useState<string | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const pendingRef = useRef<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const panel = useRef<HTMLDivElement>(null);
  const sourcePreview = useRef<HTMLDivElement>(null);
  const draftPanel = useRef<HTMLElement>(null);
  const sequence = useRef(0);
  const operation = useRef(0);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const setBusy = (value: string | null) => { pendingRef.current = value; setPending(value); };
  const accept = useCallback((value: OutcomeRun) => {
    current.current = value; setRun(value);
    edits.current = { title: value.title, body: value.draft_md }; setTitle(value.title); setBody(value.draft_md);
    setSourceId(value.input.sources[0]?.id || null);
  }, []);
  // Serialise writes and re-read the latest local edit after each awaited save.
  const flush = useCallback((): Promise<void> => {
    const work = queue.current.catch(() => {}).then(async () => {
      for (;;) {
        const value = current.current;
        if (!value || value.status !== 'review') return;
        const next = { ...edits.current };
        if (next.title === value.title && next.body === value.draft_md) return;
        const saved = await api.editOutcome(value.id, value.revision, next.title, next.body);
        current.current = saved; setRun(saved);
      }
    });
    queue.current = work; return work;
  }, []);
  const leave = useCallback(async () => {
    if (pendingRef.current && pendingRef.current !== 'generate') return false;
    try {
      await flush();
      if (pendingRef.current === 'generate' && current.current) {
        ++sequence.current; accept(await api.stopOutcome(current.current.id, false)); ++operation.current; setBusy(null);
      }
      return true;
    } catch (e) { setError(`Couldn’t keep your review edits. ${message(e)}`); return false; }
  }, [accept, flush]);
  const close = async () => { if (await leave()) onClose(); };
  useDialogFocus(open, panel, () => { void close(); }, { preventScrollOnWrap: true });
  useEffect(() => {
    if (!open) return;
    registerBeforeLeave?.(leave); return () => registerBeforeLeave?.(null);
  }, [open, leave, registerBeforeLeave]);
  useEffect(() => {
    if (!open) return;
    let alive = true; setLoading(true); setError(null); setNotice(null);
    Promise.all([api.outcomeSources(projectId), api.outcomeHistory(projectId), getProviderCatalog(), getWorkflowSettings()]).then(([pages, runs, catalog, workflows]) => {
      if (!alive) return;
      setSources(pages); setHistory(runs); setEnabled(workflows.draft.enabled);
      const available = catalog.filter(p => p.is_enabled).flatMap(p => p.models.filter(m => m.is_enabled).map(m => ({ id: m.id, label: `${m.display_name} · ${p.display_name}` })));
      setModels(available);
      setModelId(old => available.some(m => m.id === old) ? old : (available.some(m => m.id === initialModelId) ? initialModelId! : resolveWorkflowModel(workflows.draft, catalog)?.id) || '');
    }).catch(e => { if (alive) setError(message(e)); }).finally(() => { if (alive) setLoading(false); });
    return () => { alive = false; };
  }, [open, projectId, initialModelId]);
  useEffect(() => {
    if (!open || run?.status !== 'review') return;
    const timer = window.setTimeout(() => { void flush().catch(e => setError(`Review edits are still in this window. ${message(e)}`)); }, 650);
    return () => window.clearTimeout(timer);
  }, [open, title, body, run?.status, flush]);
  const action = async (name: string, work: () => Promise<void>) => {
    if (pendingRef.current) return;
    const op = ++operation.current;
    setBusy(name); setError(null); setNotice(null);
    try { await work(); } catch (e) { if (op === operation.current) setError(message(e)); } finally { if (op === operation.current) setBusy(null); }
  };
  const prepare = () => action('prepare', async () => {
    const value = await api.prepareOutcome({ request_id: crypto.randomUUID(), project_id: projectId, source_ids: selected, model_id: modelId, options });
    accept(value);
  });
  const generate = () => action('generate', async () => {
    if (!current.current) return;
    const seq = ++sequence.current;
    const value = await api.generateOutcome(current.current.id);
    if (sequence.current === seq) accept(value);
  });
  const newOutcome = (kind?: OutcomeKind) => action('new', async () => {
    await flush();
    if (current.current) { setSelected(current.current.input.sources.map(s => s.id)); setOptions({ ...current.current.input.request.options, kind: kind || current.current.input.request.options.kind }); }
    current.current = null; setRun(null); setSourceId(null);
    setHistory(await api.outcomeHistory(projectId));
  });
  const source = run?.input.sources.find(s => s.id === sourceId);
  const review = run?.status === 'review';
  const saved = run?.status === 'saved';
  const canGenerate = !!run && ['prepared', 'failed', 'interrupted'].includes(run.status) && !run.stale && enabled && models.some(m => m.id === run.input.model.id);
  const inspectSource = (id: string) => {
    if (!current.current?.input.sources.some(source => source.id === id)) { setNotice('Only selected source snapshots are available in this review.'); return; }
    setSourceId(id);
    window.requestAnimationFrame(() => { sourcePreview.current?.scrollIntoView({ block: 'nearest' }); sourcePreview.current?.focus({ preventScroll: true }); });
  };
  const backToDraft = () => {
    draftPanel.current?.scrollIntoView({ block: 'start' });
    const editor = draftPanel.current?.querySelector<HTMLElement>('[contenteditable="true"]');
    (editor || draftPanel.current)?.focus({ preventScroll: true });
  };
  const patch = (value: Partial<OutcomeOptions>) => setOptions(prev => ({ ...prev, ...value }));
  if (!open) return null;
  return <div className="outcome-layer">
    <div className="outcome-backdrop" onClick={() => { void close(); }} />
    <div className="outcome-dialog" role="dialog" aria-modal="true" aria-labelledby="outcome-heading" ref={panel}>
      <header className="outcome-header"><div><span className="project-eyebrow">{projectName}</span><h2 id="outcome-heading">{run ? labels[run.input.request.options.kind] : 'Create an outcome'}</h2></div><button type="button" aria-label="Close outcome" className="project-icon-button" disabled={!!pending && pending !== 'generate'} onClick={() => { void close(); }}><X size={20} /></button></header>
      <div className="outcome-scroll">
        {error && <div className="outcome-alert"><p role="alert">{error}</p>{run?.status === 'review' && <button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void navigator.clipboard.writeText(`# ${edits.current.title}\n\n${edits.current.body}\n\nLocal review edits; source citations refer to the original generated draft.`).then(() => setNotice('Local review text copied for recovery.'), e => setError(message(e))); }}>Copy local edits for recovery</button>}</div>}
        {notice && <div role="status"><p className="outcome-notice">{notice}</p></div>}
        {!isTauri && <p className="outcome-alert">Open the desktop app to use saved project knowledge and your configured model.</p>}
        {loading && <p role="status">Loading saved sources and model settings…</p>}
        {!enabled && !loading && <div className="outcome-notice"><p>Enable the Draft workflow and choose a model to generate an outcome. Your selections stay here.</p><button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void leave().then(ok => { if (ok) { onClose(); openWorkflowSettings(); } }); }}>Open workflow settings</button></div>}
        {!run ? <>
          <p className="outcome-intro">Turn the same project knowledge into different documents. Choose the saved pages to share with your model, then review its draft before saving.</p>
          <div className="outcome-form">
            <section><h3>Choose the outcome</h3><div className="outcome-kind" role="group" aria-label="Outcome type">{(Object.keys(labels) as OutcomeKind[]).map(kind => <button type="button" key={kind} aria-pressed={options.kind === kind} onClick={() => patch({ kind })}><strong>{labels[kind]}</strong><span>{kind === 'technical_case_study' ? 'Explain the problem, decisions, tradeoffs and results.' : 'Reflect on contributions, collaboration and learning.'}</span></button>)}</div>
              <div className="outcome-fields"><label>Audience<input maxLength={120} value={options.audience} onChange={e => patch({ audience: e.target.value })} /></label><label>Length<select value={options.length} onChange={e => patch({ length: e.target.value })}><option value="brief">Brief</option><option value="standard">Standard</option><option value="detailed">Detailed</option></select></label><label>Tone<select value={options.tone} onChange={e => patch({ tone: e.target.value })}><option value="clear">Clear</option><option value="reflective">Reflective</option><option value="formal">Formal</option></select></label><label>From (optional)<input type="date" value={options.period_from || ''} onChange={e => patch({ period_from: e.target.value || null })} /></label><label>To (optional)<input type="date" value={options.period_to || ''} onChange={e => patch({ period_to: e.target.value || null })} /></label><label>Producing model<select value={modelId} onChange={e => setModelId(e.target.value)}><option value="">Choose a configured model</option>{models.map(m => <option key={m.id} value={m.id}>{m.label}</option>)}</select></label></div><p className="outcome-muted">Dates guide the writing; page modification dates do not establish when work happened. Missing results and unclear ownership remain questions.</p>
            </section>
            <section><h3>Select saved pages <span className="outcome-muted">{selected.length}/12</span></h3><p className="outcome-muted">Only selected project members are sent. References, other pages, memory and web search are excluded.</p><div className="outcome-source-list">{sources.map(s => <label key={s.id}><input type="checkbox" checked={selected.includes(s.id)} disabled={!selected.includes(s.id) && selected.length >= 12} onChange={e => setSelected(prev => e.target.checked ? [...prev, s.id] : prev.filter(id => id !== s.id))} /><span><strong>{s.title}</strong><small>{authorLabel(s.authorship)} · version {s.version}</small></span></label>)}</div>{!sources.length && !loading && <p>No eligible saved pages. Add a page to this project first.</p>}</section>
          </div>
          {history.length > 0 && <details className="outcome-history"><summary>Recent outcomes ({history.length})</summary>{history.map(h => <button type="button" key={h.id} disabled={!!pending} onClick={() => { void action('load', async () => accept(await api.getOutcome(h.id))); }}><strong>{h.title || labels[h.kind]}</strong><span>{h.status} · {new Date(h.created_at).toLocaleDateString()}</span></button>)}</details>}
        </> : <>
          <div className="outcome-run-summary"><p><strong>{run.input.model.name}</strong> · {run.input.model.provider_name}<br /><span className="outcome-muted">{run.input.request.options.audience} · {run.input.request.options.length} · {run.input.request.options.tone}{run.input.request.options.period_from || run.input.request.options.period_to ? ` · ${run.input.request.options.period_from || 'Start unspecified'} to ${run.input.request.options.period_to || 'End unspecified'}` : ''}</span></p><span className="outcome-state">{pending === 'generate' ? 'Generating…' : run.status === 'review' ? 'Unsaved draft' : run.status}</span></div>
          {run.stale && <p className="outcome-alert" role="alert">{run.stale} Prepare a fresh outcome to use the current sources. You can still copy this draft.</p>}
          {run.error && <p className="outcome-alert" role="alert">{run.error}</p>}
          {!run.result && <p>Review the exact saved versions below. Generating sends these snapshots to the named model; it creates no page.</p>}
          <div className={`outcome-review ${run.result ? '' : 'outcome-before-generation'}`}>
            {run.result && <section className="outcome-draft" aria-label="Outcome draft" ref={draftPanel} tabIndex={-1}><label>Document title<input aria-label="Outcome document title" maxLength={160} value={title} disabled={!review || !!pending} onChange={e => { edits.current.title = e.target.value; setTitle(e.target.value); }} /></label>
              {review ? <DocumentEditor content={body} title={title} onChange={value => { edits.current.body = value; setBody(value); }} onBlur={() => { void flush().catch(e => setError(message(e))); }} onOpenEntity={entity => inspectSource(entity.id)} onSlash={() => {}} objectTypes={[]} disabled={!!pending} /> : <RichDocumentRenderer content={body} className="focus-prose" onOpenEntity={entity => inspectSource(entity.id)} />}
              <p className="outcome-muted">AI-assisted draft. Check claims and personal ownership against the evidence. Your edits are kept in private outcome history.</p>
            </section>}
            <aside className="outcome-evidence" aria-label="Selected source evidence"><h3>{run.result ? 'Evidence & open questions' : 'Review selected sources'}</h3>{run.result && <><p className="outcome-muted">Excerpts are checked against the saved snapshots. This does not verify the claims. Evidence below describes the original generated draft; your edits need your review.</p><h4>Missing or uncertain</h4>{run.result.gaps.length ? <ul>{run.result.gaps.map((gap, i) => <li key={i}>{gap}</li>)}</ul> : <p className="outcome-muted">The model reported no gaps. Review the evidence yourself.</p>}{run.result.sections.map(section => <details key={section.key}><summary>{section.key.replace(/_/g, ' ')}</summary>{section.paragraphs.map((p, i) => <div className="outcome-excerpts" key={i}><p><strong>{p.kind} · {p.ownership.replace(/_/g, ' ')}</strong><br />{p.text}</p>{p.evidence.map((e, j) => <div key={j}><blockquote>{e.quote}</blockquote><button type="button" onClick={() => inspectSource(e.source_id)}>Inspect {run.input.sources.find(s => s.id === e.source_id)?.title || e.source_id}</button></div>)}</div>)}</details>)}</>}
              <label>Saved source snapshot<select aria-label="Inspect source snapshot" value={sourceId || ''} onChange={e => setSourceId(e.target.value)}>{run.input.sources.map(s => <option key={s.id} value={s.id}>{s.title} · v{s.version} · {authorLabel(s.authorship)}</option>)}</select></label>{source && <div className="outcome-source-preview" ref={sourcePreview} tabIndex={-1} role="region" aria-label={`Saved source ${source.title}, version ${source.version}`}><h4>{source.title}</h4><p className="outcome-muted">{authorLabel(source.authorship)} · saved version {source.version}</p><RichDocumentRenderer content={source.content_md} className="focus-prose" documentTitle={source.title} onOpenEntity={() => { setNotice('Only selected source snapshots are available in this review.'); }} /></div>}{run.result && <button type="button" className="project-secondary-button" onClick={backToDraft}>Back to draft</button>}
            </aside>
          </div>
        </>}
      </div>
      <footer className="outcome-footer">
        {!run ? <><span className="outcome-muted">No page is created until you save a reviewed draft.</span><button type="button" className="project-primary-button" disabled={!!pending || loading || !isTauri || !selected.length || !modelId || !options.audience.trim()} onClick={() => { void prepare(); }}>{pending === 'prepare' ? 'Preparing…' : 'Review sources & model'}</button></> : <>
          <div className="outcome-footer-group"><button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void newOutcome(); }}>New outcome</button>{run.result && <button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void newOutcome(run.input.request.options.kind === 'technical_case_study' ? 'performance_self_review' : 'technical_case_study'); }}>Reuse sources for {run.input.request.options.kind === 'technical_case_study' ? 'self-review' : 'case study'}</button>}</div>
          <div className="outcome-footer-group">
            {run.result && <><button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void action('copy', async () => { await flush(); await navigator.clipboard.writeText(await api.outcomeMarkdown(run.id)); setNotice('Markdown copied with source versions and attribution.'); onExported?.(run.id); }); }}>Copy Markdown</button><button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void action('export', async () => { await flush(); const path = await api.exportOutcome(run.id); if (path) { setNotice(`Exported Markdown to ${path}`); onExported?.(run.id); } }); }}>Export Markdown</button></>}
            {review && <><button type="button" className="project-secondary-button" disabled={!!pending} onClick={() => { void action('dismiss', async () => { await flush(); accept(await api.stopOutcome(run.id, true)); }); }}>Dismiss draft</button><button type="button" className="project-primary-button" disabled={!!pending || !!run.stale} onClick={() => { void action('save', async () => { await flush(); const value = current.current!; const receipt = await api.saveOutcome(value.id, value.revision); accept({ ...value, status: 'saved', artifact_id: receipt.artifact_id }); onSaved(); setNotice(receipt.mirror_warning || 'Saved as an AI-authored page in this project.'); }); }}>{pending === 'save' ? 'Saving…' : 'Save as project page'}</button></>}
            {saved && run.artifact_id && <button type="button" className="project-primary-button" disabled={!!pending} onClick={() => { onClose(); onOpenArtifact(run.artifact_id!, projectId); }}>Open saved page</button>}
            {canGenerate && <button type="button" className="project-primary-button" disabled={!!pending} onClick={() => { void generate(); }}>{pending === 'generate' ? 'Generating…' : run.status === 'prepared' ? 'Generate draft' : 'Retry generation'}</button>}
            {pending === 'generate' && <button type="button" className="project-secondary-button" onClick={() => { void close(); }}>Stop & close</button>}
          </div>
        </>}
      </footer>
    </div>
  </div>;
}
