import { useEffect, useRef, useState } from 'react';
import { getProviderCatalog } from '../api/ipc';
import { askWorkspace, cancelWorkspaceAnswer, type WorkspaceAnswer } from '../api/workspaceAnswers';
import { getEnabledModels, resolveWorkflowModel, openWorkflowSettings } from '../api/workflowSettings';
import { useWorkflowSettings } from '../hooks/useWorkflowSettings';
import type { ProviderEntry } from '../types/sthira';
import '../styles/workspace-answers.css';

export function WorkspaceAnswersPanel({ onOpenArtifact, initialQuestion='', onQuestionChange, onOpenSettings=openWorkflowSettings }: { onOpenArtifact: (id: string) => void; initialQuestion?:string; onQuestionChange?:(value:string)=>void; onOpenSettings?:()=>void }) {
  const [question, setQuestion] = useState(initialQuestion), [catalog, setCatalog] = useState<ProviderEntry[]>([]);
  const [modelId, setModelId] = useState(''), [answer, setAnswer] = useState<WorkspaceAnswer | null>(null);
  const [error, setError] = useState(''), [loading, setLoading] = useState(true), [pending, setPending] = useState(false);
  const { settings, loading: workflowLoading, error: workflowError } = useWorkflowSettings();
  const active = useRef<string | null>(null), epoch = useRef(0);
  useEffect(() => {
    let mounted = true;
    getProviderCatalog().then(value => { if (mounted) setCatalog(value); }).catch(reason => { if (mounted) setError(String(reason)); }).finally(() => { if (mounted) setLoading(false); });
    const reset = () => { ++epoch.current; if (active.current) void cancelWorkspaceAnswer(active.current).catch(() => {}); active.current = null; setPending(false); setAnswer(null); setQuestion(''); onQuestionChange?.(''); setError(''); };
    window.addEventListener('sthira:vault-reset', reset);
    return () => { mounted = false; ++epoch.current; if (active.current) void cancelWorkspaceAnswer(active.current).catch(() => {}); active.current = null; window.removeEventListener('sthira:vault-reset', reset); };
  }, []);
  const models = getEnabledModels(catalog);
  const selected = modelId || resolveWorkflowModel(settings.chat, catalog)?.id || '';
  const model = models.find(value => value.id === selected);
  const stop = () => { ++epoch.current; const id = active.current; active.current = null; setPending(false); if (id) void cancelWorkspaceAnswer(id).catch(reason => setError(String(reason))); };
  const submit = async () => {
    if (active.current || !question.trim() || !model || !settings.chat.enabled) return;
    const id = `workspace-answer:${crypto.randomUUID()}`, generation = ++epoch.current;
    active.current = id; setPending(true); setError(''); setAnswer(null);
    try { const value = await askWorkspace(question.trim(), selected, id); if (generation === epoch.current) setAnswer(value); }
    catch (reason) { if (generation === epoch.current) setError(String(reason)); }
    finally { if (generation === epoch.current) { active.current = null; setPending(false); } }
  };
  return <section className="workspace-answers" aria-label="Ask your workspace">
    <p>Ask about saved personal pages. Sthira sends relevant excerpts to your selected model. No web search; no page is created.</p>
    <form onSubmit={event => { event.preventDefault(); void submit(); }}>
      <label>Question about saved pages<textarea aria-label="Question about saved pages" value={question} maxLength={2000} disabled={pending} onChange={event => { setQuestion(event.target.value); onQuestionChange?.(event.target.value); setAnswer(null); }} placeholder="What did we decide about the launch?" /></label>
      <label>Answer model<select aria-label="Answer model" value={selected} disabled={pending || loading || workflowLoading} onChange={event => { setModelId(event.target.value); setAnswer(null); }}><option value="">Choose an enabled model</option>{models.map(value => <option value={value.id} key={value.id}>{value.display_name}</option>)}</select></label>
      {(!settings.chat.enabled || (!loading && !model)) && <p>Enable Document chat &amp; workspace answers and choose a model in <button type="button" className="workspace-answer-link" onClick={onOpenSettings}>Settings → Workflows</button>.</p>}
      {workflowError && <p role="alert">{workflowError}</p>}
      <div className="workspace-answer-actions"><button type="submit" className="sthira-button-primary" disabled={pending || loading || workflowLoading || !!workflowError || !settings.chat.enabled || !model || !question.trim()}>Ask saved pages</button>{pending && <button type="button" className="sthira-button-secondary" onClick={stop}>Stop answering</button>}</div>
    </form>
    {pending && <p role="status">Retrieving saved evidence and answering with {model?.display_name}…</p>}
    {error && <p role="alert">{error}</p>}
    {answer && <div aria-live="polite" className="workspace-answer-result"><p className="workspace-answer-attribution">Answer from {answer.model_name} · saved-page excerpts</p>
      {answer.insufficient_evidence ? <p>I couldn’t find enough saved evidence to answer this. Try a more specific question or save a relevant page first.</p> : answer.claims.map((claim, index) => {
        const source = answer.sources[claim.source_index - 1];
        return <article key={index}><p>{claim.text}</p><blockquote>{claim.quote}</blockquote>{source && <button type="button" className="workspace-answer-link" onClick={() => onOpenArtifact(source.artifact_id)}>{source.title} · version {source.version}</button>}</article>;
      })}
      <p className="workspace-answer-attribution">AI synthesis can be mistaken. Quotes show the evidence used; opening a source shows its current saved version.</p>
    </div>}
  </section>;
}
