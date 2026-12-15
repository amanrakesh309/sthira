import { useAgentTasks } from '../context/AgentTasksContext';
import { cancelAgentRun } from '../api/workspaceAgent';
import { useWorkflowSettings } from '../hooks/useWorkflowSettings';
import { openWorkflowSettings } from '../api/workflowSettings';
import React, { useEffect, useRef, useState } from 'react';
import { ArrowUp, MessageSquare, X, Loader2 } from 'lucide-react';
import ReactMarkdown, { defaultUrlTransform } from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { DocumentEditReview } from './DocumentEditReview';
import { decideDocumentEdit, discussDocument, getDocumentConversation, selectDocumentConversationModel, type Conversation, type ConversationTurn } from '../api/conversation';
import type { Artifact, ProviderEntry } from '../types/sthira';
import { getProviderCatalog, isTauri } from '../api/ipc';
import { useDelayedPending, useOverlayExitGhost } from '../utils/motion';

// Conversation rows are append-only within a mounted document. A delayed read
// must not erase an acknowledged turn or regress a reviewed/finished response.
const mergeConversation=(previous:Conversation,next:Conversation):Conversation=>{
  if(previous.turns.some(turn=>!next.turns.some(item=>item.id===turn.id)))return previous;
  return {...next,turns:next.turns.map(turn=>{const old=previous.turns.find(item=>item.id===turn.id);return old&&((old.reply&&!turn.reply)||(old.error&&!turn.error)||(old.proposal_state!=='pending'&&turn.proposal_state==='pending')||(old.proposal_state==='reverted'&&turn.proposal_state==='applied'))?old:turn;})};
};
interface ResearchReceipt {
  prose: string;
  json: string;
  status: 'saved' | 'recovered';
}
// Only the versioned receipt belonging to this turn/document is folded away.
// Ordinary model JSON remains part of the visible reply.
function researchReceipt(turn: ConversationTurn, artifactId: string): ResearchReceipt | null {
  if (!turn.reply) return null;
  for (const match of turn.reply.matchAll(/^```json\s*\n([\s\S]*?)^```[ \t]*$/gm)) {
    try {
      const value = JSON.parse(match[1]);
      if (value?.kind === 'research_generation' && value.version === 1 &&
          value.generation_key === turn.id && value.artifact_id === artifactId &&
          (value.status === 'saved' || value.status === 'recovered')) {
        return { prose: `${turn.reply.slice(0, match.index)}${turn.reply.slice(match.index! + match[0].length)}`.trim(), json: match[1].trim(), status: value.status };
      }
    } catch { /* Preserve malformed JSON as ordinary conversation text. */ }
  }
  return null;
}
interface Props {
  sessionNamespace?: string;
  onOpenArtifact?: (id:string)=>void;
  artifactId: string; initialConversation: Conversation; open: boolean; busy: boolean;
  /** Parent read started before this version can precede a local model selection. */
  conversationReadVersion?: number;
  modelId?: string; modelName: string; currentContent: string;
  onClose: () => void; onApplyingChange: (applying: boolean) => void; beforeRequest: () => Promise<boolean>;
  onApplied: (artifact: Artifact, changeSetId: string | null) => void;
}
export function DocumentChatPanel({ onOpenArtifact, sessionNamespace, artifactId, initialConversation, conversationReadVersion = 0, open, busy, modelId, modelName, currentContent, onClose, onApplyingChange, beforeRequest, onApplied }: Props) {
  const workflows = useWorkflowSettings();
  const tasks=useAgentTasks();
  const chatEnabled = !workflows.loading && !workflows.error && workflows.settings.chat.enabled;
  const normalize = (text: string) => text.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').replace(/\n+$/, '').normalize('NFC');
  const [conversation, setConversation] = useState(initialConversation);
  const [catalog, setCatalog] = useState<ProviderEntry[]>([]);
  const [catalogLoading, setCatalogLoading] = useState(true);
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const [catalogReload, setCatalogReload] = useState(0);
  const [changingModel, setChangingModel] = useState(false);
  const [draft, setDraft] = useState(() => { try { return sessionNamespace ? sessionStorage.getItem(`sthira.chat-draft:${sessionNamespace}:${artifactId}`) || '' : ''; } catch { return ''; } });
  useEffect(() => { if(sessionNamespace) try { const saved=sessionStorage.getItem(`sthira.chat-draft:${sessionNamespace}:${artifactId}`); if(saved)setDraft(current => current || saved); } catch { /* Keep the current draft. */ } }, [sessionNamespace, artifactId]);
  const updateDraft = (value: string) => {
    setDraft(value);
    if(sessionNamespace) try {const key=`sthira.chat-draft:${sessionNamespace}:${artifactId}`;if(value)sessionStorage.setItem(key,value);else sessionStorage.removeItem(key);} catch { /* Keep the current draft. */ }
  };
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [review, setReview] = useState<ConversationTurn | null>(null);
  const [proposeEdit, setProposeEdit] = useState(false);
  const alive = useRef(true);
  const running = useRef(false);
  const mutation = useRef(0);
  const refreshRequest=useRef(0);
  const chosenModel = useRef<{ model: Pick<Conversation, 'model_id' | 'model_name'>; readVersion: number } | null>(null);
  const latestParentRead = useRef(conversationReadVersion);
  latestParentRead.current = conversationReadVersion;
  const input = useRef<HTMLTextAreaElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const drawerRef = useRef<HTMLElement>(null);
  useOverlayExitGhost(open, drawerRef, 'drawer', `document-chat:${artifactId}`);
  const showPending = useDelayedPending(pending, 150);
  useEffect(() => {
    const choice = chosenModel.current;
    const next = choice && conversationReadVersion <= choice.readVersion
      ? { ...initialConversation, ...choice.model } : initialConversation;
    if (choice && conversationReadVersion > choice.readVersion) chosenModel.current = null;
    setConversation(previous => mergeConversation(previous, next));
  }, [initialConversation]);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => { if (open) input.current?.focus(); }, [open]);
  useEffect(() => { if (open) end.current?.scrollIntoView?.({ block: 'nearest' }); }, [conversation.turns.length, pending, open]);
  const refresh = async () => {
    const version = mutation.current, request=++refreshRequest.current;
    const next = await getDocumentConversation(artifactId);
    if (alive.current && next && !running.current && version === mutation.current && request===refreshRequest.current) {
      // This read began after the acknowledged selection; the store is authoritative.
      chosenModel.current = null;
      setConversation(previous => mergeConversation(previous, next));
    }
  };
  useEffect(() => {
    if (!open) return;
    void refresh().catch(e => { if (alive.current) setError(String(e)); });
    const timer = conversation.turns.some(turn => !turn.reply && !turn.error)
      ? window.setInterval(() => { void refresh().catch(() => {}); }, 3000) : undefined;
    return () => { if (timer) window.clearInterval(timer); };
  }, [open, tasks.revision, conversation.turns.some(turn => !turn.reply && !turn.error)]);
  useEffect(() => {
    if (!open) return;
    let active = true;
    setCatalogLoading(true); setCatalogError(null);
    getProviderCatalog().then(value => { if (active) setCatalog(value); })
      .catch(() => { if (active) setCatalogError('Couldn’t load available models.'); })
      .finally(() => { if (active) setCatalogLoading(false); });
    return () => { active = false; };
  }, [open, catalogReload]);
  useEffect(() => {
    const refresh = () => setCatalogReload(value => value + 1);
    window.addEventListener('sthira:catalog-changed', refresh);
    return () => window.removeEventListener('sthira:catalog-changed', refresh);
  }, []);
  const availableProviders = catalog.filter(provider => provider.is_enabled);
  const availableModels = availableProviders.flatMap(provider => provider.models.filter(model => model.is_enabled));
  const defaultModel = availableModels.find(model => model.is_default) || availableModels[0];
  const selectedId = conversation.model_id || workflows.settings.chat.model_id || modelId || defaultModel?.id || '';
  const selectedModel = availableModels.find(model => model.id === selectedId);
  const selectedName = selectedModel?.display_name || selectedModel?.model_identifier || conversation.model_name || modelName;
  const unavailable = !catalogLoading && !catalogError && !!selectedId && !selectedModel;
  const activeTurn=conversation.turns.find(turn=>turn.agent_run_id&&!turn.reply&&!turn.error);
  const canSend = isTauri && !activeTurn && chatEnabled && !pending && !changingModel && !busy && !catalogLoading && !!selectedId && !unavailable;
  const chooseModel = async (nextId: string) => {
    if (running.current || busy || nextId === selectedId) return;
    running.current = true; mutation.current += 1;
    setChangingModel(true); setError(null);
    try {
      const next = await selectDocumentConversationModel(artifactId, nextId);
      if (alive.current) {
        chosenModel.current = { model: { model_id: next.model_id, model_name: next.model_name }, readVersion: latestParentRead.current };
        setConversation(previous=>mergeConversation(previous,next));
      }
    } catch (error) { if (alive.current) setError(String(error)); }
    finally { mutation.current += 1; running.current = false; if (alive.current) setChangingModel(false); }
  };
  const send = async (event?: React.FormEvent) => {
    event?.preventDefault();
    if (!draft.trim() || running.current || !canSend) return;
    running.current = true; mutation.current += 1; setPending(true); setError(null);
    const message = draft.trim();
    try {
      if (!(await beforeRequest()) || !alive.current) return;
      const next = await discussDocument(artifactId, message, selectedId, proposeEdit);
      // A queued message belongs to its original document even after navigation.
      if (!next.turns.at(-1)?.error && sessionNamespace) try {const key=`sthira.chat-draft:${sessionNamespace}:${artifactId}`;if(sessionStorage.getItem(key)?.trim()===message)sessionStorage.removeItem(key);}catch{}
      if (!alive.current) return;
      setConversation(previous=>mergeConversation(previous,next));
      // Keep unsent text when the provider failed; the attempted message is durable too.
      if (!next.turns.at(-1)?.error) { setDraft(current => { if(current.trim() !== message)return current; if(sessionNamespace)try{sessionStorage.removeItem(`sthira.chat-draft:${sessionNamespace}:${artifactId}`);}catch{} return ''; }); }
    } catch (e) { if (alive.current) setError(String(e)); }
    finally { mutation.current += 1; running.current = false; if (alive.current) setPending(false); }
  };
  const decide = async (turn: ConversationTurn, apply: boolean) => {
    if (running.current || busy || (apply && researchReceipt(turn, artifactId)?.status === 'recovered')) return;
    running.current = true; mutation.current += 1; setPending(true); setError(null);
    if (apply) onApplyingChange(true);
    try {
      if (apply && (!(await beforeRequest()) || !alive.current)) return;
      const artifact = await decideDocumentEdit(artifactId, turn.id, apply);
      if (!alive.current) return;
      if (apply) onApplied(artifact, null);
      const next = await getDocumentConversation(artifactId);
      if (!alive.current) return;
      if (apply) onApplied(artifact, next?.turns.find(t => t.id === turn.id)?.change_set_id || null);
      if (next) setConversation(previous=>mergeConversation(previous,next));
      setReview(null);
    } catch (e) { if (alive.current) setError(String(e)); }
    finally { mutation.current += 1; running.current = false; if (alive.current) { setPending(false); onApplyingChange(false); } }
  };
  const stopTask=async()=>{if(!activeTurn?.agent_run_id||running.current)return;running.current=true;setPending(true);setError(null);try{await cancelAgentRun(activeTurn.agent_run_id);const next=await getDocumentConversation(artifactId);if(alive.current&&next)setConversation(previous=>mergeConversation(previous,next));}catch(e){if(alive.current)setError(String(e));}finally{running.current=false;if(alive.current)setPending(false);}};
  const reviewReceipt = review ? researchReceipt(review, artifactId) : null;
  return <aside ref={drawerRef} id="document-chat" className={`document-chat ${open ? 'sthira-motion-drawer' : ''}`} aria-label="Document conversation" hidden={!open}
    onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); if (review) setReview(null); else onClose(); } }}>
    <header className="document-chat-header"><div><MessageSquare size={17} /><h2>Conversation</h2></div>
      <button type="button" className="focus-icon-button" aria-label="Close conversation" onClick={onClose}><X size={18} /></button></header>
    <div className="document-chat-scroll" role="region" aria-label="Conversation context and history" tabIndex={0}>
    <p className="document-chat-context">{initialConversation.mode === 'document' ? 'Document' : initialConversation.mode === 'plan' ? 'Plan' : 'Research'}<br />Sthira works with this saved document and conversation. Edits are yours to approve.</p>
    {!chatEnabled && <p className="workflow-setup-notice" role="status">{workflows.loading ? 'Loading chat settings…' : workflows.error ? 'Chat settings are unavailable.' : 'Document chat is disabled. Your conversation remains saved.'} <button type="button" onClick={openWorkflowSettings}>Open Settings</button></p>}
    <div className="document-chat-model-control">
      <label htmlFor="document-chat-model">Model</label>
      <select id="document-chat-model" aria-label="Conversation model" title={selectedName} value={selectedId}
        disabled={pending || changingModel || busy || catalogLoading || availableModels.length === 0}
        onChange={event => void chooseModel(event.target.value)}>
        {!selectedId && <option value="">{catalogLoading ? 'Loading models…' : 'Choose a model'}</option>}
        {selectedId && !selectedModel && <option value={selectedId}>{selectedName}{unavailable ? ' (unavailable)' : ''}</option>}
        {availableProviders.map(provider => <optgroup key={provider.id} label={provider.display_name}>
          {provider.models.filter(model => model.is_enabled).map(model => <option key={model.id} value={model.id}>{model.display_name || model.model_identifier}</option>)}
        </optgroup>)}
      </select>
      {changingModel && <span role="status">Saving model…</span>}
      {catalogError && <p role="status">{catalogError} <button type="button" onClick={() => setCatalogReload(value => value + 1)}>Retry models</button></p>}
      {unavailable && <p role="status">This model is unavailable. Choose an enabled model to continue.</p>}
      {!catalogLoading && !catalogError && availableModels.length === 0 && <p role="status">Enable a model in Settings to continue.</p>}
    </div>
    {error && <div className="document-chat-error"><p role="alert">{error}</p><button type="button" onClick={() => { void refresh().catch(e => setError(String(e))); }}>Reload conversation</button></div>}
      <div className="document-chat-messages" role="log" aria-label="Conversation messages" aria-live="polite">
        {conversation.turns.length === 0 && <div className="document-chat-empty"><h3>Think it through.</h3><p>Ask a follow-up, explore an alternative, or request an edit to this document.</p></div>}
        {conversation.initial_prompt && <details className="document-chat-goal"><summary>Original goal</summary><p>{conversation.initial_prompt}</p></details>}
        {conversation.turns.map(turn => {
          const receipt = researchReceipt(turn, artifactId);
          return <article className="document-chat-turn" key={turn.id}>
          <div className="document-chat-user"><span>You</span><p>{turn.user_text}</p></div>
          <div className="document-chat-assistant"><span className="document-chat-model-attribution">Sthira · {turn.model_name || 'Model not recorded'}{turn.provider_name ? ` · ${turn.provider_name}` : ''}</span>
            {turn.reply ? <ReactMarkdown remarkPlugins={[remarkGfm]} urlTransform={url=>url.startsWith('sthira://artifact/')?url:defaultUrlTransform(url)} components={{a:({href,children})=>href?.startsWith('sthira://artifact/')?<button type="button" className="document-chat-review-button" onClick={()=>onOpenArtifact?.(href.slice('sthira://artifact/'.length))}>{children}</button>:<a href={href} target="_blank" rel="noreferrer">{children}</a>}}>{receipt?.prose ?? turn.reply}</ReactMarkdown> : <p className="document-chat-error">{turn.error || (turn.agent_run_id?'Agent task queued or working. You can keep editing.':'No reply saved yet. If this request was interrupted, you can send it again.')}</p>}
            {receipt && <details className="document-chat-goal"><summary>Research receipt</summary><pre><code>{receipt.json}</code></pre></details>}
            {receipt?.status === 'recovered' && <p className="document-chat-basis-note">Your newer document was kept. This recovered draft is available for reference.</p>}
            {turn.proposed_content_md && turn.proposal_state === 'pending' && <button type="button" className="document-chat-review-button" disabled={!!turn.agent_run_id&&!['review','completed'].includes(turn.agent_status||'')} onClick={() => setReview(turn)}>Review suggested edit</button>}
            {turn.agent_run_id&&turn.reply&&normalize(currentContent)!==normalize(turn.basis_content_md)&&<p className="document-chat-basis-note">Your document has changed since this context was captured.</p>}
            {turn.agent_run_id&&<button type="button" className="document-chat-task-link" onClick={()=>window.dispatchEvent(new CustomEvent('sthira:open-agent-run',{detail:turn.agent_run_id}))}>View agent activity</button>}
            {turn.proposed_content_md && turn.proposal_state !== 'pending' && <p className="document-chat-decision">{turn.proposal_state === 'applied' ? 'Edit applied' : turn.proposal_state === 'reverted' ? 'Edit undone' : 'Suggestion dismissed'}</p>}
          </div>
        </article>; })}
        {(showPending||activeTurn) && <p className="document-chat-pending">{activeTurn ? <span className="sthira-agent-active-dot" aria-hidden="true" /> : <Loader2 size={16} className="animate-spin" aria-hidden="true" />}<span role="status">{activeTurn?'Working in the background…':'Saving request…'}</span></p>}
        {activeTurn&&<button type="button" className="document-chat-review-button" disabled={pending} onClick={()=>void stopTask()}>Stop agent task</button>}
        <div ref={end} />
      </div>
    </div>
      <form className="document-chat-compose" onSubmit={send}>
        <label className="document-chat-edit-option"><input type="checkbox" checked={proposeEdit} onChange={e => setProposeEdit(e.target.checked)} disabled={pending} /> Suggest a document edit</label>
        <label className="sr-only" htmlFor="document-chat-input">Message about this document</label>
        <textarea ref={input} id="document-chat-input" rows={3} maxLength={8000} value={draft} onChange={e => updateDraft(e.target.value)} placeholder="Ask a follow-up…" disabled={pending}
          onKeyDown={e => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void send(); } }} />
        <div><span>{activeTurn ? 'Keep editing; send a follow-up when this task finishes.' : busy ? 'Available when generation finishes.' : 'Enter to send · Shift+Enter for a new line'}</span><button type="submit" className="sthira-button-primary" disabled={!canSend || !draft.trim()} aria-label="Send message"><ArrowUp size={17} /></button></div>
      </form>
    {review && open && <DocumentEditReview current={currentContent} proposed={review.proposed_content_md || ''} summary={reviewReceipt?.prose ?? review.reply ?? ''}
      stale={reviewReceipt?.status === 'recovered' || normalize(currentContent) !== normalize(review.basis_content_md)} pending={pending} busy={busy} error={error}
      onClose={() => setReview(null)} onApply={() => void decide(review, true)} onDismiss={() => void decide(review, false)} />}
  </aside>;
}
