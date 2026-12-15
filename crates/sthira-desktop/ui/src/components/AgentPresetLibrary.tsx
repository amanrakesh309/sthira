import {agentSkillsEnabled,type AgentSkillRef} from '../api/agentSkills';
import {useAgentSkillCatalog,type AgentSkillCatalog} from '../hooks/useAgentSkillCatalog';
import {AgentSkillPicker,SuggestedSkillPreview} from './AgentSkills';
import {useEffect, useId, useRef, useState} from 'react';
import {ArrowDown, BookOpen, ChevronDown, Plus} from 'lucide-react';
import {agentPresetsEnabled} from '../data/agentPresets';
import {
  builtinAgentPresetPreviews, createAgentPreset, duplicateAgentPreset, listAgentPresets,
  nativeAgentPresets, setAgentPresetArchived, updateAgentPreset,
  type AgentPresetDraft, type AgentPresetRecord, type AgentPresetSelection,
} from '../api/agentPresets';
import '../styles/agent-preset-library.css';

export interface AgentPresetSetup {modelId: string; projectId: string | null; toolConnectionIds: string[];}
export interface AgentPresetDependencies {models: {id: string; name: string}[]; projects: {id: string; name: string}[]; tools: {id: string; name: string}[];}
interface Props {
  goal: string;
  onUse: (goal: string, allowEdits: boolean, basis?: AgentPresetSelection, presetName?: string, suggestedSkills?: AgentSkillRef[]) => void;
  disabled: boolean;
  currentSetup?: AgentPresetSetup;
  skillCatalog?: AgentSkillCatalog;
  dependencies?: AgentPresetDependencies;
  onDraftChange?: (dirty: boolean, pending: boolean) => void;
}
interface EditSession {key: string; basis: AgentPresetSelection | null; draft: AgentPresetDraft; initial: AgentPresetDraft; dirty: boolean; remember: boolean; error: string;}
const emptyDraft = (): AgentPresetDraft => ({name: '', purpose: '', instructions: '', outcome: '', exampleInput: '', exampleOutput: '', needs: null, allowEdits: false, preferredModelId: null, preferredProjectId: null, preferredToolConnectionIds: []});
const copyDraft = (preset: AgentPresetDraft): AgentPresetDraft => ({name: preset.name, purpose: preset.purpose, instructions: preset.instructions, outcome: preset.outcome, exampleInput: preset.exampleInput, exampleOutput: preset.exampleOutput, needs: preset.needs, allowEdits: preset.allowEdits, preferredModelId: preset.preferredModelId, preferredProjectId: preset.preferredProjectId, preferredToolConnectionIds: [...preset.preferredToolConnectionIds], ...(preset.suggestedSkills !== undefined ? {suggestedSkills: preset.suggestedSkills.map(ref=>({...ref}))} : {})});
const message = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason)).replace(/^Invariant violation:\s*/, '');
const hasSuggestions = (draft: AgentPresetDraft) => !!(draft.preferredModelId || draft.preferredProjectId || draft.preferredToolConnectionIds.length);

export function AgentPresetLibrary({goal, onUse, disabled, currentSetup, dependencies, onDraftChange, skillCatalog}: Props) {
  const [open, setOpen] = useState(false), [items, setItems] = useState<AgentPresetRecord[]>([]);
  const localSkillCatalog = useAgentSkillCatalog(agentSkillsEnabled() && !skillCatalog && open);
  const skills = skillCatalog ?? localSkillCatalog;
  const [selected, setSelected] = useState<string | null>(null), [showArchived, setShowArchived] = useState(false);
  const [confirm, setConfirm] = useState(false), [error, setError] = useState(''), [loadNotice, setLoadNotice] = useState('');
  const [loading, setLoading] = useState(false), [nativeCatalog, setNativeCatalog] = useState(false), [pending, setPending] = useState(false);
  const [editor, setEditor] = useState<EditSession | null>(null), [reloadConfirm, setReloadConfirm] = useState(false);
  const [retained, setRetained] = useState<EditSession[]>([]);
  const id = useId(), trigger = useRef<HTMLButtonElement>(null), newButton = useRef<HTMLButtonElement>(null), editButton = useRef<HTMLButtonElement>(null), nameInput = useRef<HTMLInputElement>(null);
  const alive = useRef(true), generation = useRef(0), reads = useRef(0), pendingRef = useRef(false);
  const cache = useRef(new Map<string, EditSession>()), changed = useRef(onDraftChange); changed.current = onDraftChange;
  const previousEditor = useRef(false);
  const current = (token: number) => alive.current && generation.current === token;
  const preset = items.find(item => item.id === selected);
  const dirty = editor?.dirty === true || retained.length > 0;
  const retain = (session: EditSession | null, key?: string) => {
    if (session) cache.current.set(session.key, session); else if (key) cache.current.delete(key);
    setRetained([...cache.current.values()].filter(item => item.dirty));
  };
  const authoring = nativeAgentPresets() && nativeCatalog && agentPresetsEnabled();
  const blocked = disabled || pending;
  const load = async () => {
    const token = generation.current, request = ++reads.current;
    setLoading(true); setLoadNotice('');
    try {
      const rows = await listAgentPresets(true);
      if (!current(token) || request !== reads.current) return;
      setItems(rows); setNativeCatalog(nativeAgentPresets());
      if (!nativeAgentPresets()) setLoadNotice('Personal preset editing is available in the desktop development app. Browser previews do not save presets.');
    } catch (reason) {
      if (!current(token) || request !== reads.current) return;
      setItems(builtinAgentPresetPreviews()); setNativeCatalog(false);
      setLoadNotice(`Personal preset editing is unavailable in this build. Built-in instructions are still available. ${message(reason)}`);
    } finally { if (current(token) && request === reads.current) setLoading(false); }
  };
  useEffect(() => { if (open) void load(); }, [open]);
  useEffect(() => {
    alive.current = true;
    const reset = () => {
      ++generation.current; ++reads.current; cache.current.clear(); setRetained([]); pendingRef.current = false;
      setOpen(false); setItems([]); setSelected(null); setEditor(null); setConfirm(false); setPending(false); setLoading(false); setError(''); setLoadNotice(''); setNativeCatalog(false); setReloadConfirm(false);
      changed.current?.(false, false);
    };
    window.addEventListener('sthira:vault-reset', reset);
    return () => {alive.current = false; ++generation.current; ++reads.current; changed.current?.(false, false); window.removeEventListener('sthira:vault-reset', reset);};
  }, []);
  useEffect(() => { changed.current?.(dirty, pending); }, [dirty, pending]);
  useEffect(() => {
    const hadEditor = previousEditor.current; previousEditor.current = editor !== null;
    if (editor && !hadEditor) nameInput.current?.focus();
    else if (!editor && hadEditor) (editButton.current ?? newButton.current)?.focus();
  }, [editor !== null]);

  const edit = (source?: AgentPresetRecord) => {
    if (!authoring || blocked || (source && (source.builtIn || source.archived))) return;
    const key = source?.id ?? '__new__', retained = cache.current.get(key);
    const draft = source ? copyDraft(source) : emptyDraft();
    const session = retained ?? {key, basis: source ? {id: source.id, expectedRevision: source.revision} : null, draft, initial: copyDraft(draft), dirty: false, remember: false, error: ''};
    setEditor(session); setConfirm(false); setError(''); setReloadConfirm(false);
  };
  const updateDraft = (patch: Partial<AgentPresetDraft>, remember = editor?.remember ?? false) => {
    if (!editor || blocked) return;
    const draft = {...editor.draft, ...patch};
    const next = {...editor, draft, remember, dirty: JSON.stringify(draft) !== JSON.stringify(editor.initial), error: ''};
    retain(next); setEditor(next);
  };
  const closeEditor = () => {if (pendingRef.current) return; setEditor(null); setReloadConfirm(false);};
  const perform = async (operation: () => Promise<AgentPresetRecord>, onSaved?: (row: AgentPresetRecord) => void) => {
    if (pendingRef.current || disabled || !authoring) return;
    const token = generation.current; pendingRef.current = true; setPending(true); setError(''); changed.current?.(dirty, true);
    ++reads.current; setLoading(false);
    try {
      const row = await operation(); if (!current(token)) return;
      setItems(previous => previous.some(item => item.id === row.id) ? previous.map(item => item.id === row.id ? row : item) : [...previous, row]);
      setSelected(row.archived && !showArchived ? null : row.id); setConfirm(false); onSaved?.(row);
    } catch (reason) {
      if (!current(token)) return;
      if (editor) { const failed = {...editor, error: message(reason)}; retain(failed); setEditor(failed); }
      else setError(message(reason));
    } finally { if (current(token)) {pendingRef.current = false; setPending(false);} }
  };
  const save = (event: React.FormEvent) => {
    event.preventDefault(); if (!editor) return;
    const active = editor, draft = copyDraft(editor.draft);
    void perform(() => active.basis ? updateAgentPreset(active.basis.id, active.basis.expectedRevision, draft) : createAgentPreset(draft), () => {retain(null, active.key); setEditor(null); setReloadConfirm(false);});
  };
  const reloadEditor = async () => {
    if (!editor?.basis || pendingRef.current) return;
    const active = editor, token = generation.current; pendingRef.current = true; setPending(true);
    try {
      const rows = await listAgentPresets(true); if (!current(token)) return;
      const source = rows.find(item => item.id === active.basis!.id);
      if (!source || source.archived || source.builtIn) throw new Error('This personal preset is unavailable for editing. Your fields are still here.');
      const draft = copyDraft(source), next = {...active, basis: {id: source.id, expectedRevision: source.revision}, initial: copyDraft(draft), draft, dirty: false, remember: false, error: ''};
      setItems(rows); retain(next); setEditor(next); setReloadConfirm(false);
    } catch (reason) {if (current(token)) setEditor({...active, error: message(reason)});}
    finally {if (current(token)) {pendingRef.current = false; setPending(false);}}
  };
  const apply = (append = false) => {
    if (!preset || preset.archived || blocked) return;
    const instructions = `${preset.name}\n\n${preset.instructions}`;
    const text = append ? `${goal}\n\n${instructions}` : instructions;
    if (new TextEncoder().encode(text).byteLength > 8000) {setError('This would exceed the goal limit of 8,000 UTF-8 bytes. Your draft is unchanged.'); return;}
    try {
      if (agentSkillsEnabled() && preset.suggestedSkills?.length) onUse(text, preset.allowEdits, nativeCatalog ? {id: preset.id, expectedRevision: preset.revision} : undefined, preset.name, preset.suggestedSkills.map(ref=>({...ref})));
      else onUse(text, preset.allowEdits, nativeCatalog ? {id: preset.id, expectedRevision: preset.revision} : undefined, preset.name);
      setConfirm(false); setError(''); setOpen(false); trigger.current?.focus();
    } catch (reason) {setError(message(reason));}
  };
  const suggestions = (draft: AgentPresetDraft) => hasSuggestions(draft) && <div className="agent-preset-suggestions"><p className="agent-helper">Setup suggestions only. Choose the model, sources and grants explicitly in Agent setup.</p><dl>
    {draft.preferredModelId && <><dt>Model suggestion</dt><dd>{dependencies?.models.find(item => item.id === draft.preferredModelId)?.name ?? 'Unavailable model'}</dd></>}
    {draft.preferredProjectId && <><dt>Project suggestion</dt><dd>{dependencies?.projects.find(item => item.id === draft.preferredProjectId)?.name ?? 'Unavailable project'}</dd></>}
    {draft.preferredToolConnectionIds.length > 0 && <><dt>Tool suggestions</dt><dd>{draft.preferredToolConnectionIds.map(tool => <span key={tool}>{dependencies?.tools.find(item => item.id === tool)?.name ?? 'Unavailable tool'}</span>)}</dd></>}
  </dl></div>;

  return <section className="agent-presets" aria-label="Agent presets">
    <div className="agent-preset-intro"><div><h2>Start with a focus</h2><p>Choose a preset, then review your goal, model and sources.</p></div><button ref={trigger} type="button" className="agent-secondary" disabled={blocked} aria-expanded={open} aria-controls={id} onClick={() => {setOpen(value => !value); setEditor(null); setConfirm(false); setError('');}}><BookOpen size={15} aria-hidden="true"/> {open ? 'Close presets' : 'Browse presets'}<ChevronDown size={14} aria-hidden="true"/></button></div>
    {retained.some(item => item.key !== editor?.key) && <div className="agent-preset-retained"><p>Unsaved preset drafts stay here until you save or discard them.</p><ul>{retained.filter(item => item.key !== editor?.key).map(item => <li key={item.key} role="group" aria-label={`${item.draft.name || 'Untitled preset'} unsaved edits`}><span>{item.draft.name || 'Untitled preset'}</span><div><button type="button" className="agent-link" disabled={blocked} onClick={() => {setOpen(true); setSelected(item.basis?.id ?? null); setEditor(item); setConfirm(false); setError(''); setReloadConfirm(false);}}>Resume preset draft</button><button type="button" className="agent-link" disabled={blocked} onClick={() => retain(null, item.key)}>Discard preset draft</button></div></li>)}</ul></div>}
    {open && <div id={id} className="agent-preset-browser">
      <div className="agent-preset-toolbar"><button ref={newButton} type="button" className="agent-secondary" disabled={!authoring || blocked || !!editor} onClick={() => edit()}><Plus size={15} aria-hidden="true"/>New preset</button><label><input type="checkbox" checked={showArchived} disabled={blocked || !!editor} onChange={event => {setShowArchived(event.target.checked); setSelected(null); setConfirm(false); setError('');}}/>Show archived presets</label>{!editor && <button type="button" className="agent-link" disabled={blocked || loading} onClick={() => void load()}>Refresh presets</button>}</div>
      {loading && <p role="status" className="agent-helper">Loading presets…</p>}
      {loadNotice && <p id={`${id}-availability`} role="status" className="agent-helper agent-preset-notice">{loadNotice}</p>}
      {error && <p role="alert" className="agent-error">{error}</p>}
      {editor ? <form className="agent-preset-editor" aria-label={editor.basis ? 'Edit personal preset' : 'New personal preset'} onSubmit={save} onKeyDown={event => {if (event.key === 'Escape' && !pending) {event.preventDefault(); event.stopPropagation(); closeEditor();}}}>
        <header><h3>{editor.basis ? 'Edit personal preset' : 'New personal preset'}</h3><p>Save reusable instructions. Saving does not run the agent.</p></header>
        <label htmlFor={`${id}-name`}>Preset name</label><input ref={nameInput} id={`${id}-name`} value={editor.draft.name} disabled={blocked} required onChange={event => updateDraft({name: event.target.value})}/>
        <label htmlFor={`${id}-purpose`}>Purpose</label><textarea id={`${id}-purpose`} rows={2} value={editor.draft.purpose} disabled={blocked} required onChange={event => updateDraft({purpose: event.target.value})}/>
        <label htmlFor={`${id}-instructions`}>Instructions</label><textarea id={`${id}-instructions`} rows={6} value={editor.draft.instructions} disabled={blocked} required onChange={event => updateDraft({instructions: event.target.value})}/>
        <label htmlFor={`${id}-outcome`}>Expected outcome (optional)</label><textarea id={`${id}-outcome`} rows={2} value={editor.draft.outcome} disabled={blocked} onChange={event => updateDraft({outcome: event.target.value})}/>
        <details className="agent-preset-optional"><summary>Examples and setup notes (optional)</summary><label htmlFor={`${id}-example-input`}>Example input</label><textarea id={`${id}-example-input`} rows={2} value={editor.draft.exampleInput} disabled={blocked} onChange={event => updateDraft({exampleInput: event.target.value})}/><label htmlFor={`${id}-example-output`}>Example output</label><textarea id={`${id}-example-output`} rows={2} value={editor.draft.exampleOutput} disabled={blocked} onChange={event => updateDraft({exampleOutput: event.target.value})}/><label htmlFor={`${id}-needs`}>Setup notes</label><textarea id={`${id}-needs`} rows={2} value={editor.draft.needs ?? ''} disabled={blocked} onChange={event => updateDraft({needs: event.target.value || null})}/></details>
        <label className="agent-preset-check"><input type="checkbox" checked={editor.draft.allowEdits} disabled={blocked} onChange={event => updateDraft({allowEdits: event.target.checked})}/>Prefer change proposals</label><p className="agent-helper">Response only is the default. This preference never grants permission; proposal mode and each tool grant remain explicit below.</p>
        <details className="agent-preset-optional"><summary>Optional setup suggestions</summary><p className="agent-helper">Suggestions are remembered only when you choose them. They never change Agent setup automatically.</p>{currentSetup && <label className="agent-preset-check"><input type="checkbox" checked={editor.remember} disabled={blocked} onChange={event => {const checked = event.target.checked; updateDraft(checked ? {preferredModelId: currentSetup.modelId || null, preferredProjectId: currentSetup.projectId, preferredToolConnectionIds: [...currentSetup.toolConnectionIds]} : {preferredModelId: editor.initial.preferredModelId, preferredProjectId: editor.initial.preferredProjectId, preferredToolConnectionIds: [...editor.initial.preferredToolConnectionIds]}, checked);}}/>Remember current setup as suggestions</label>}{suggestions(editor.draft)}{hasSuggestions(editor.draft) && <button type="button" className="agent-link" disabled={blocked} onClick={() => updateDraft({preferredModelId: null, preferredProjectId: null, preferredToolConnectionIds: []}, false)}>Clear setup suggestions</button>}</details>
        {editor.error && <p role="alert" className="agent-error">{editor.error}</p>}
        {agentSkillsEnabled() && <AgentSkillPicker kind="suggested" value={editor.draft.suggestedSkills ?? []} onChange={refs=>updateDraft({suggestedSkills:refs.map(({id,revision})=>({id,revision}))})} catalog={skills} disabled={blocked}/>}
        {reloadConfirm && <div className="agent-preset-confirm" role="group" aria-label="Replace unsaved preset fields"><p>Load the latest saved version and replace these unsaved fields?</p><button type="button" className="agent-secondary" disabled={blocked} onClick={() => void reloadEditor()}>Load saved version</button><button type="button" className="agent-secondary" disabled={blocked} onClick={() => setReloadConfirm(false)}>Keep editing</button></div>}
        <footer className="agent-form-actions">{editor.basis && !reloadConfirm && <button type="button" className="agent-link" disabled={blocked} onClick={() => setReloadConfirm(true)}>Reload saved preset</button>}<button type="button" className="agent-secondary" disabled={pending} onClick={closeEditor}>Cancel editing</button><button type="submit" className="agent-primary" aria-describedby={loadNotice ? `${id}-availability` : undefined} disabled={blocked || !authoring || !editor.draft.name.trim() || !editor.draft.purpose.trim() || !editor.draft.instructions.trim()}>{pending ? 'Saving…' : 'Save preset'}</button></footer>
      </form> : <>
        <ul className="agent-preset-grid" aria-label="Available presets">{items.filter(item => showArchived || !item.archived).map(item => <li key={item.id}><button type="button" disabled={blocked} aria-pressed={selected === item.id} onClick={() => {setSelected(item.id); setConfirm(false); setError('');}}><strong>{item.name}</strong><span>{item.purpose}</span><small>{item.builtIn ? 'Built-in' : 'Personal'}{item.archived ? ' · Archived' : ''}</small></button></li>)}</ul>
        {!loading && items.filter(item => showArchived || !item.archived).length === 0 && <p className="agent-helper">No presets here yet. Create a personal preset or show archived presets.</p>}
        {preset && (showArchived || !preset.archived) && <section className="agent-preset-preview" aria-label={`${preset.name} preview`}><p className="agent-eyebrow">{preset.builtIn ? 'Built-in · Read-only' : `Personal · Revision ${preset.revision}`}{preset.archived ? ' · Archived' : ''}</p><h3>{preset.name}</h3>{preset.outcome && <p>{preset.outcome}</p>}<p className="agent-helper">{preset.allowEdits ? 'May need change proposals. Enable that choice explicitly below.' : 'Response-only preference. Reads saved evidence and returns a response.'}</p>
          {(preset.exampleInput || preset.exampleOutput) && <dl>{preset.exampleInput && <><dt>Example request</dt><dd>{preset.exampleInput}</dd></>}{preset.exampleOutput && <><dt>Illustrative result</dt><dd>{preset.exampleOutput}</dd></>}</dl>}<details><summary>Instructions to customize</summary><p>{preset.instructions}</p></details>{preset.needs && <p className="agent-helper">{preset.needs}</p>}{suggestions(preset)}{agentSkillsEnabled() && <SuggestedSkillPreview references={preset.suggestedSkills ?? []} catalog={skills}/>}
          <p className="agent-helper">Review the goal, model, sources and permission choice below. Response-only presets narrow the selected mode; other presets never enable proposals. Web and external tools need your explicit grants. Start working runs the agent; changes still need review.</p>
          <div className="agent-preset-manage">{!preset.builtIn && !preset.archived && <button ref={editButton} type="button" className="agent-secondary" disabled={blocked || !authoring} onClick={() => edit(preset)}>Edit preset</button>}<button type="button" className="agent-secondary" disabled={blocked || !authoring} onClick={() => void perform(() => duplicateAgentPreset(preset.id, preset.revision))}>Duplicate preset</button>{!preset.builtIn && <button type="button" className="agent-link" disabled={blocked || !authoring} onClick={() => void perform(() => setAgentPresetArchived(preset.id, preset.revision, !preset.archived))}>{preset.archived ? 'Restore preset' : 'Archive preset'}</button>}</div>
          {confirm ? <div role="group" aria-label="Keep your unsent goal" className="agent-preset-confirm"><p>You have an unsent goal. Keep its words and append these instructions, or explicitly replace it.</p><div className="agent-form-actions"><button type="button" className="agent-primary" disabled={blocked} onClick={() => apply(true)}>Append instructions</button><button type="button" className="agent-secondary" disabled={blocked} onClick={() => apply()}>Replace goal</button><button type="button" className="agent-secondary" onClick={() => {setConfirm(false); setError('');}}>Cancel</button></div></div> : <button type="button" className="agent-primary" disabled={blocked || preset.archived} onClick={() => goal.trim() ? setConfirm(true) : apply()}><ArrowDown size={14} aria-hidden="true"/>Use this preset</button>}
        </section>}
      </>}
    </div>}
  </section>;
}
