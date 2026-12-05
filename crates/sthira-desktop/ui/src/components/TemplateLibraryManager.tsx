import { createPortal } from 'react-dom';
import { useDialogFocus } from '../hooks/useDialogFocus';
import { isPublicBeta } from '../releaseProfile';
import { ContextInfo } from './ContextInfo';
import { DirectoryMenu, type DirectoryMenuItem } from './DirectoryMenu';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Archive, Copy, Eye, FileText, MoreHorizontal, Pencil, Plus, RotateCcw, Star, Trash2, X, CheckCircle2, AlertTriangle,
} from 'lucide-react';
import { FormattedMarkdownView } from './FormattedMarkdownView';
import {
  archiveSynthesisTemplate, clearSynthesisTemplateDefault, createSynthesisTemplate,
  deleteSynthesisTemplate, duplicateSynthesisTemplate, listSynthesisTemplates,
  restoreSynthesisTemplate, setSynthesisTemplateDefault, updateSynthesisTemplate,
  renderTemplateSkeleton, SYNTHESIS_TEMPLATES_CHANGED,
  type SynthesisTemplate, type SynthesisTemplateDraft, type TemplateTarget,
} from '../api/synthesisTemplates';
import '../styles/template-library.css';

type Filter = 'all' | TemplateTarget;
type Editor = { mode: 'create' | 'edit'; draft: SynthesisTemplateDraft } | null;

const emptyDraft = (target: TemplateTarget): SynthesisTemplateDraft => ({
  id: null,
  name: '',
  target_mode: target === 'capture' ? 'capture' : target,
  description: '',
  template_skeleton_md: '# {{title}}\n\n## Section\n',
  guidance: '',
  expected_version: null,
});

const badge = (template: SynthesisTemplate) => template.is_builtin ? 'Built-in' : 'Custom';
const label = (target: string) => target === 'research' ? 'Research' : target === 'plan' ? 'Plan' : 'Pages';

export function TemplateLibraryManager() {
  const structureInput = useRef<HTMLTextAreaElement>(null);
  const editorPanel = useRef<HTMLDivElement>(null), nameInput = useRef<HTMLInputElement>(null);
  const [templates, setTemplates] = useState<SynthesisTemplate[]>([]);
  const [filter, setFilter] = useState<Filter>('all');
  const [includeArchived, setIncludeArchived] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [pending, setPending] = useState(false);
  const [editor, setEditor] = useState<Editor>(null);
  const previewRef = useRef<HTMLElement>(null);
  const previewOpener=useRef<HTMLButtonElement|null>(null);
  useDialogFocus(editor !== null, editorPanel, () => setEditor(null), { initialFocus: nameInput, preventScrollOnWrap: true });
  const [previewId, setPreviewId] = useState<string | null>(null);
  const [pageSize, setPageSize] = useState(50);

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const rows = await listSynthesisTemplates(null, { includeArchived, limit: pageSize });
      setTemplates(rows);
    } catch (failure) {
      setError(String(failure));
    } finally {
      setLoading(false);
    }
  }, [includeArchived, pageSize]);

  useEffect(() => { void load(); }, [load]);
  useEffect(() => {
    const refresh = () => { void load(); };
    const filterEvent = (event: Event) => {
      const value = (event as CustomEvent<TemplateTarget>).detail;
      if (value === 'research' || value === 'plan' || value === 'capture') setFilter(value);
    };
    window.addEventListener(SYNTHESIS_TEMPLATES_CHANGED, refresh);
    window.addEventListener('sthira:template-manager-filter', filterEvent);
    return () => {
      window.removeEventListener(SYNTHESIS_TEMPLATES_CHANGED, refresh);
      window.removeEventListener('sthira:template-manager-filter', filterEvent);
    };
  }, [load]);

  useEffect(() => {
    if (!editor) return;
    const keyboard = (event: KeyboardEvent) => { if (event.key === 'Escape') { event.preventDefault(); setEditor(null); } };
    document.addEventListener('keydown', keyboard, true);
    return () => document.removeEventListener('keydown', keyboard, true);
  }, [editor]);

  const visible = useMemo(
    () => templates.filter(template => filter === 'all' || template.target_mode === filter),
    [templates, filter]
  );
  const preview = templates.find(template => template.id === previewId) || null;
  useEffect(() => {
    if (!preview) return;
    previewRef.current?.focus({ preventScroll: true });
    previewRef.current?.scrollIntoView?.({ block: 'nearest', behavior: 'instant' });
  }, [preview?.id]);

  const defaults = useMemo(() => ({
    research: templates.find(template => template.target_mode === 'research' && template.is_default && template.archived_at === null) || null,
    plan: templates.find(template => template.target_mode === 'plan' && template.is_default && template.archived_at === null) || null,
  }), [templates]);

  const run = async (action: () => Promise<void>, message: string) => {
    setPending(true);
    setError('');
    setNotice('');
    try {
      await action();
      setNotice(message);
      await load();
    } catch (failure) {
      setError(String(failure instanceof Error ? failure.message : failure));
    } finally {
      setPending(false);
    }
  };

  const insertStructure = (text: string) => {
    if (!editor || !structureInput.current) return;
    const input = structureInput.current;
    const body = editor.draft.template_skeleton_md, caret = input.selectionEnd;
    const before = body.slice(0, caret), after = body.slice(caret);
    const insertion = `${before && !before.endsWith('\n\n') ? '\n\n' : ''}${text}\n\n`;
    if (body.length + insertion.length > 20000) { setError('Template structure must fit within 20,000 characters.'); return; }
    setEditor({ ...editor, draft: { ...editor.draft, template_skeleton_md: before + insertion + after } });
    input.focus({ preventScroll: true });
    requestAnimationFrame(() => { if (input.isConnected) input.setSelectionRange(caret + insertion.length, caret + insertion.length); });
  };

  const save = async () => {
    if (!editor) return;
    const draft = editor.draft;
    await run(async () => {
      if (editor.mode === 'create') {
        const created = await createSynthesisTemplate(draft);
        setPreviewId(created.id);
      } else {
        const updated = await updateSynthesisTemplate(draft);
        setPreviewId(updated.id);
      }
      setEditor(null);
    }, 'Template saved.');
  };

  const duplicate = (template: SynthesisTemplate) => void run(async () => {
    const copy = await duplicateSynthesisTemplate(template.id);
    setPreviewId(copy.id);
  }, 'Template duplicated. Edit the copy to customize it.');

  const remove = (template: SynthesisTemplate) => {
    const confirmation = window.confirm(
      `Delete “${template.name}”? Existing pages and saved research runs keep their recorded template snapshot. This cannot be undone.`
    );
    if (!confirmation) return;
    void run(async () => { await deleteSynthesisTemplate(template.id); }, 'Template deleted. Existing pages were not changed.');
  };

  const archive = (template: SynthesisTemplate) => {
    const confirmation = window.confirm(
      `Archive “${template.name}”? It stops appearing for new runs, stops being a default, and existing pages stay unchanged.`
    );
    if (!confirmation) return;
    void run(async () => { await archiveSynthesisTemplate(template.id, template.version); }, 'Template archived.');
  };

  return (
    <section className="template-library" data-testid="template-library">
      <div className="settings-section-header template-library-header">
        <div className="context-info-heading">
          <h3 className="settings-section-title">Templates</h3>
          <ContextInfo title="templates">Reuse a structure for Pages, Research, or Plan. Templates guide structure and leave source access and approvals under your control.</ContextInfo>
        </div>
        <button type="button" className="template-primary" data-testid="template-new" disabled={pending}
          onClick={() => { setEditor({ mode: 'create', draft: emptyDraft(filter === 'all' ? 'research' : filter) }); setPreviewId(null); }}>
          <Plus size={15} /> New template
        </button>
      </div>

      <div className="template-defaults" aria-label="Workflow defaults">
        {(['research', 'plan'] as const).map(mode => (
          <div key={mode} className="template-default-row" data-testid={`template-default-row-${mode}`}>
            <span className="template-default-label">{label(mode)} default</span>
            <span className="template-default-value">{defaults[mode]?.name || 'No default — inherit nothing'}</span>
            {defaults[mode] && (
              <button type="button" className="template-link" data-testid={`template-clear-default-${mode}`} disabled={pending}
                onClick={() => void run(() => clearSynthesisTemplateDefault(mode), 'Default cleared for ' + label(mode) + '.')}>
                Clear
              </button>
            )}
          </div>
        ))}
      </div>

      <div className="template-filter-bar">
        <div className="template-filters" role="group" aria-label="Filter templates">
          {(['all', 'research', 'plan', 'capture'] as const).map(value => (
            <button key={value} type="button" data-testid={`template-filter-${value}`}
              aria-pressed={filter === value} className={filter === value ? 'active' : ''}
              onClick={() => setFilter(value)}>
              {value === 'all' ? 'All' : label(value)}
            </button>
          ))}
        </div>
        <label className="template-archive-toggle">
          <input type="checkbox" checked={includeArchived} onChange={event => setIncludeArchived(event.target.checked)} />
          <span>Show archived</span>
        </label>
      </div>

      {error && <p role="alert" className="template-alert error" data-testid="template-error">{error}</p>}
      {notice && <p role="status" className="template-alert success" data-testid="template-notice">{notice}</p>}

      {!loading && <section className="template-starter-gallery" aria-label="Starter examples">
        <div className="template-starter-heading"><h4>{filter === 'all' || filter === 'capture' ? 'Page' : label(filter)} starters</h4><p>Preview a structure, then duplicate it to make it your own. Page structures insert from Page actions → Structure; Research and Plan templates are chosen before a run.</p></div>
        <div className="template-starter-cards">{visible.filter(template => template.is_builtin && template.archived_at === null && (filter !== 'all' || template.target_mode === 'capture')).map(template => <article key={template.id}>
          <h5>{template.name.replace(/^(Capture|Page|Research|Plan):\s*/, '')}</h5>
          <p>{template.description}</p>
          <ul aria-label="Structure outline">{template.template_skeleton_md.split('\n').filter(line => line.startsWith('## ')).slice(0, 3).map((line, index) => <li key={index}>{line.slice(3)}</li>)}</ul>
          <button type="button" className="template-secondary" aria-label={`Preview example ${template.name}`} onClick={event => { previewOpener.current=event.currentTarget; setPreviewId(template.id); }}><Eye size={14} aria-hidden="true" />Preview structure</button>
        </article>)}</div>
      </section>}

      <div className="template-library-grid">
        <div className="template-list" aria-busy={loading} data-testid="template-list">
          {loading && <p className="template-empty" role="status">Loading templates…</p>}
          {!loading && visible.length === 0 && (
            <p className="template-empty" data-testid="template-empty">
              No {filter === 'all' ? '' : label(filter).toLowerCase() + ' '}templates yet. Create one, or duplicate a built-in structure.
            </p>
          )}
          {visible.length > 0 && <div className="template-table-scroll" role="region" aria-label="Template library table" tabIndex={0}>
            <table className="template-table" aria-label="Templates">
              <caption className="sr-only">Saved template structures. Preview a template or open its actions to manage it.</caption>
              <colgroup><col /><col className="template-col-workflow" /><col className="template-col-kind" /><col className="template-col-status" /><col className="template-col-updated" /><col className="template-col-actions" /></colgroup>
              <thead><tr><th scope="col">Template</th><th scope="col">Workflow</th><th scope="col">Type</th><th scope="col">Status</th><th scope="col">Updated</th><th scope="col">Actions</th></tr></thead>
              <tbody>{visible.map(template => {
                const updated = template.updated_at > 0 ? new Date(template.updated_at) : null;
                const actions: DirectoryMenuItem[] = [];
                if (!template.is_builtin && template.archived_at === null) actions.push({
                  id: 'edit', label: 'Edit', icon: <Pencil size={14} />, testId: `template-edit-${template.id}`,
                  onSelect: () => setEditor({ mode: 'edit', draft: {
                    id: template.id, name: template.name, target_mode: template.target_mode,
                    description: template.description, template_skeleton_md: template.template_skeleton_md,
                    guidance: template.guidance, expected_version: template.version,
                  } }),
                });
                actions.push({ id: 'duplicate', label: 'Duplicate', icon: <Copy size={14} />, testId: `template-duplicate-${template.id}`, onSelect: () => duplicate(template) });
                if (template.target_mode !== 'capture' && template.archived_at === null && !template.is_default) actions.push({
                  id: 'default', label: 'Set default', icon: <Star size={14} />, testId: `template-default-${template.id}`,
                  onSelect: () => void run(() => setSynthesisTemplateDefault(template.target_mode, template.id), label(template.target_mode) + ' default updated.'),
                });
                actions.push(template.archived_at === null ? {
                  id: 'archive', label: 'Archive', icon: <Archive size={14} />, testId: `template-archive-${template.id}`, onSelect: () => archive(template),
                } : {
                  id: 'restore', label: 'Restore', icon: <RotateCcw size={14} />, testId: `template-restore-${template.id}`,
                  onSelect: () => void run(async () => { await restoreSynthesisTemplate(template.id); }, 'Template restored.'),
                });
                if (!template.is_builtin) actions.push({ id: 'delete', label: 'Delete', icon: <Trash2 size={14} />, danger: true, testId: `template-delete-${template.id}`, onSelect: () => remove(template) });
                return <tr key={template.id} data-testid={`template-list-item-${template.id}`} className={previewId === template.id ? 'selected' : undefined}>
                  <th scope="row"><span className="template-name" title={template.name}>{template.name}</span>{template.description && <span className="template-description" title={template.description}>{template.description}</span>}</th>
                  <td>{label(template.target_mode)}</td>
                  <td><span className={`template-kind ${template.is_builtin ? 'builtin' : 'custom'}`}>{badge(template)}</span></td>
                  <td>{template.archived_at !== null ? <span className="template-archived-badge">Archived</span> : template.is_default ? <span className="template-default-badge"><Star size={12} aria-hidden="true" />Default</span> : <span>Active</span>}</td>
                  <td>{updated && Number.isFinite(updated.getTime()) ? <time dateTime={updated.toISOString()} title={updated.toLocaleString()}>{updated.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' })}</time> : <span aria-label="Update date unavailable">—</span>}<span className="template-revision">Revision {template.version}</span></td>
                  <td><div className="template-row-actions"><button type="button" className="template-secondary" id={`template-preview-trigger-${template.id}`} data-testid={`template-preview-${template.id}`} aria-label={`Preview ${template.name}`} aria-expanded={previewId === template.id} aria-controls={previewId === template.id ? 'template-preview' : undefined} onClick={event => { previewOpener.current=event.currentTarget; setPreviewId(template.id); }}><Eye size={14} aria-hidden="true" />Preview</button><DirectoryMenu label={`Actions for ${template.name}`} testId={`template-actions-${template.id}`} icon={<MoreHorizontal size={18} />} items={actions} disabled={pending} /></div></td>
                </tr>;
              })}</tbody>
            </table>
          </div>}
          {templates.length >= pageSize && (
            <button type="button" className="template-secondary" data-testid="template-load-more" disabled={pending || loading}
              onClick={() => setPageSize(size => size + 50)}>Load more templates</button>
          )}
        </div>

        {preview && <aside ref={previewRef} tabIndex={-1} className="template-preview-pane" id="template-preview" aria-label={`Preview of ${preview.name}`} data-testid="template-preview">
              <div className="template-preview-head">
                <div>
                  <p className="template-preview-kicker">{label(preview.target_mode)} · {badge(preview)} · Revision {preview.version}</p>
                  <h4>{preview.name}</h4>
                </div>
                <button type="button" aria-label="Close preview" className="template-icon" onClick={() => { setPreviewId(null); (previewOpener.current?.isConnected?previewOpener.current:document.getElementById(`template-preview-trigger-${preview.id}`))?.focus(); }}><X size={15} /></button>
              </div>
              {preview.description && <p className="template-preview-description">{preview.description}</p>}
              {preview.guidance && (
                <p className="template-preview-guidance"><strong>Guidance</strong><span>{preview.guidance}</span></p>
              )}
              <div className="template-preview-body" data-testid="template-preview-body">
                <FormattedMarkdownView content={renderTemplateSkeleton(preview.template_skeleton_md, 'Example page title')} />
              </div>
              <p className="template-preview-note">Preview shows the structure with an example title. Unknown placeholders stay visible; templates cannot execute code, read files, fetch URLs, or grant tools.</p>
        </aside>}
      </div>

      {editor && createPortal(
        <div className="template-editor" role="dialog" aria-modal="true" aria-label={editor.mode === 'create' ? 'Create template' : 'Edit template'} data-testid="template-editor">
          <div className="template-editor-card" ref={editorPanel}>
            <div className="template-editor-head">
              <h4>{editor.mode === 'create' ? 'New template' : 'Edit template'}</h4>
              <button type="button" className="template-icon" aria-label="Close template editor" onClick={() => setEditor(null)}><X size={16} /></button>
            </div>
            <div className="template-form">
              <label>Name
                <input ref={nameInput} data-testid="template-name" autoFocus value={editor.draft.name} maxLength={120} disabled={pending}
                  onChange={event => setEditor({ ...editor, draft: { ...editor.draft, name: event.target.value } })} />
              </label>
              <label>Workflow
                <select data-testid="template-target-mode" value={editor.draft.target_mode} disabled={pending}
                  onChange={event => setEditor({ ...editor, draft: { ...editor.draft, target_mode: event.target.value as TemplateTarget } })}>
                  <option value="research">Research</option>
                  <option value="plan">Plan</option>
                  <option value="capture">Capture (optional editor structure)</option>
                </select>
              </label>
              <label className="wide">Description
                <textarea data-testid="template-description" rows={2} maxLength={2000} value={editor.draft.description} disabled={pending}
                  onChange={event => setEditor({ ...editor, draft: { ...editor.draft, description: event.target.value } })} />
              </label>
              {import.meta.env.DEV && import.meta.env.VITE_DEV_TEMPLATE_LIBRARY === '1' && !isPublicBeta() && <div className="wide template-structure-tools" role="group" aria-label="Insert a passive structure">
                <button type="button" className="template-secondary" disabled={pending} onClick={() => insertStructure('## [Section title]')}>Add section</button>
                <button type="button" className="template-secondary" disabled={pending} onClick={() => insertStructure('- [ ] [First check]\n- [ ] [Next check]')}>Add checklist</button>
                <button type="button" className="template-secondary" disabled={pending} onClick={() => insertStructure('| Item | Notes |\n| --- | --- |\n| [Item] | [Notes] |')}>Add table</button>
              </div>}
              <label className="wide">Markdown structure
                <textarea ref={structureInput} data-testid="template-skeleton" rows={10} maxLength={20000} value={editor.draft.template_skeleton_md} disabled={pending}
                  onChange={event => setEditor({ ...editor, draft: { ...editor.draft, template_skeleton_md: event.target.value } })} />
              </label>
              <label className="wide">Generation guidance (optional)
                <textarea data-testid="template-guidance" rows={3} maxLength={4000} value={editor.draft.guidance} disabled={pending}
                  onChange={event => setEditor({ ...editor, draft: { ...editor.draft, guidance: event.target.value } })} />
              </label>
              <p className="template-form-note">
                Only <code>{'{{title}}'}</code> is substituted. Other placeholders stay visible. Guidance is subordinate to evidence, scope, and owner-review rules.
              </p>
              {editor.draft.target_mode === 'capture' && (
                <p className="template-form-note"><AlertTriangle size={13} /> Capture structures are optional starting points and never call a model.</p>
              )}
            </div>
            <div className="template-editor-actions">
              <button type="button" className="template-secondary" onClick={() => setEditor(null)} disabled={pending}>Cancel</button>
              <button type="button" className="template-primary" data-testid="template-save" disabled={pending || !editor.draft.name.trim() || !editor.draft.template_skeleton_md.trim()} onClick={() => void save()}>
                <CheckCircle2 size={15} /> {editor.mode === 'create' ? 'Create template' : 'Save changes'}
              </button>
            </div>
            <div className="template-editor-preview">
              <FileText size={14} />
              <p>{renderTemplateSkeleton(editor.draft.template_skeleton_md, 'Example page title').split('\n').filter((line: string) => line.startsWith('#')).slice(0, 6).join(' · ') || 'Add Markdown headings to see a structure summary.'}</p>
            </div>
          </div>
        </div>, document.body
      )}
    </section>
  );
}
