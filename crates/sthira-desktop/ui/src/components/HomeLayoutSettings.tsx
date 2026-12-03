import { useCallback, useEffect, useRef, useState } from 'react';
import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Columns2, Plus, Rows2, Trash2 } from 'lucide-react';
import { defaultHomeLayout, getHomeLayout, saveHomeLayout, type HomeBlock, type HomeLayout, type HomeLayoutView } from '../api/homeLayout';
import { addBlockToRows, combineWithNextRow, HomeAddBlockDialog, HomeCustomizingBar, countHomeBlocks, MAX_HOME_BLOCKS, MAX_HOME_ROWS, moveBlockHorizontal, moveBlockVertical, moveRow, removeBlock, stackRow } from './HomeCustomizer';
import '../styles/home-layout-settings.css';

type LeaveGuard = (() => Promise<boolean>) | null;
export function HomeLayoutSettings({ registerBeforeLeave }: { registerBeforeLeave?: (guard: LeaveGuard) => void }) {
  const [view, setView] = useState<HomeLayoutView | null>(null);
  const [draft, setDraft] = useState<HomeLayout | null>(null);
  const [loading, setLoading] = useState(true), [saving, setSaving] = useState(false);
  const [ready, setReady] = useState(false);
  const [error, setError] = useState(''), [notice, setNotice] = useState('');
  const [target, setTarget] = useState<number | null | undefined>();
  const [labels, setLabels] = useState<Record<string, string>>({});
  const epoch = useRef(0), pending = useRef(false);
  const load = useCallback(async () => {
    const request = ++epoch.current;
    setLoading(true); setReady(false); setError(''); setTarget(undefined);
    try {
      const value = await getHomeLayout();
      if (request !== epoch.current) return;
      setView(value); setDraft(structuredClone(value.state.layout)); setReady(true);
    } catch (e) { if (request === epoch.current) setError(String(e)); }
    finally { if (request === epoch.current) setLoading(false); }
  }, []);
  useEffect(() => {
    void load();
    const reset = () => { pending.current = false; setSaving(false); setView(null); setDraft(null); setLabels({}); setNotice(''); void load(); };
    window.addEventListener('sthira:vault-reset', reset);
    return () => { ++epoch.current; window.removeEventListener('sthira:vault-reset', reset); };
  }, [load]);
  const dirty = !!view && !!draft && JSON.stringify(view.state.layout) !== JSON.stringify(draft);
  useEffect(() => {
    registerBeforeLeave?.(async () => {
      if (pending.current || dirty) {
        setError('Save or cancel your Home layout changes before leaving. Your edits are still here.');
        return false;
      }
      return true;
    });
    return () => registerBeforeLeave?.(null);
  }, [dirty, registerBeforeLeave]);
  const update = (change: (value: HomeLayout) => HomeLayout) => {
    if (!ready || loading || pending.current) return;
    setNotice(''); setError(''); setDraft(value => value ? change(value) : value);
  };
  const save = async () => {
    if (!ready || !view || !draft || loading || pending.current) return;
    const request = epoch.current;
    pending.current = true; setSaving(true); setError(''); setNotice('');
    try {
      const value = await saveHomeLayout(view.vault_id, view.state.revision, draft);
      if (request !== epoch.current) return;
      setView(value); setDraft(structuredClone(value.state.layout)); setTarget(undefined);
      setNotice('Home layout saved.'); window.dispatchEvent(new Event('sthira:home-layout-changed'));
    } catch (e) { if (request === epoch.current) setError(String(e)); }
    finally { if (request === epoch.current) { pending.current = false; setSaving(false); } }
  };
  const label = (block: HomeBlock) => {
    if (block.kind === 'capture') return 'Capture';
    if (block.kind === 'projects') return 'Your projects';
    if (block.kind === 'recent') return 'Pick up where you left off';
    const saved = view?.blocks.find(item => item.id === block.id);
    return block.label || labels[block.id] || (saved?.kind === 'item' ? saved.title : saved?.type_name) || (block.kind === 'item' ? 'Saved item' : 'Object list');
  };
  return <section className="home-layout-settings" aria-label="Home layout settings">
    <div className="settings-section-header"><h3 className="settings-section-title">Home layout</h3><p className="settings-section-sub">Choose the title, visible sections and arrangement of Home. Removing a section keeps its saved pages and projects.</p></div>
    {loading && <p role="status">Loading Home layout…</p>}
    {!draft ? error && <div role="alert"><p>{error}</p><button type="button" className="settings-btn-secondary" onClick={() => void load()}>Retry Home layout</button></div> : <>
      <HomeCustomizingBar draft={draft} canSave={ready} loading={loading} saving={saving} error={error}
        onAddSection={() => setTarget(null)} onReset={() => update(() => defaultHomeLayout())}
        onCancel={() => { if (pending.current || !view) return; setDraft(structuredClone(view.state.layout)); setTarget(undefined); setError(''); setNotice('Unsaved layout changes cancelled.'); }}
        onSave={() => void save()} onReload={() => void load()} />
      {notice && <p role="status" className="settings-notice">{notice}</p>}
      <fieldset disabled={!ready || loading || saving} className="home-layout-settings-fields"><label>Home title<input aria-label="Home title" value={draft.title} maxLength={100} onChange={e => update(value => ({ ...value, title: e.target.value }))} /></label><label>Description (optional)<input aria-label="Home description" value={draft.description} maxLength={240} onChange={e => update(value => ({ ...value, description: e.target.value }))} /></label></fieldset>
      <fieldset disabled={!ready || loading || saving} className="home-layout-settings-rows" aria-label="Home section arrangement">
        {draft.rows.map((row, rowIndex) => <section className="home-layout-settings-row" key={row.id} data-columns={row.blocks.length} aria-label={`Row ${rowIndex + 1} arrangement`}>
          <header><label><input type="checkbox" aria-label={`Show row ${rowIndex + 1} on Home`} checked={!row.hidden} onChange={e => update(value => ({ ...value, rows: value.rows.map(item => item.id === row.id ? { ...item, hidden: !e.target.checked } : item) }))} />Show on Home</label><span className="home-row-badge">Row {rowIndex + 1} · {row.blocks.length === 2 ? 'Two columns' : 'Full width'}</span></header>
          <div className="home-layout-row-actions">
            <button type="button" aria-label={`Move row ${rowIndex + 1} up`} disabled={rowIndex === 0} onClick={() => update(value => ({ ...value, rows: moveRow(value.rows, rowIndex, rowIndex - 1) }))}><ArrowUp size={15} />Move up</button>
            <button type="button" aria-label={`Move row ${rowIndex + 1} down`} disabled={rowIndex === draft.rows.length - 1} onClick={() => update(value => ({ ...value, rows: moveRow(value.rows, rowIndex, rowIndex + 1) }))}><ArrowDown size={15} />Move down</button>
            {row.blocks.length === 2 ? <button type="button" disabled={draft.rows.length >= MAX_HOME_ROWS} onClick={() => update(value => ({ ...value, rows: stackRow(value.rows, rowIndex) }))}><Rows2 size={15} />Stack</button> : draft.rows[rowIndex + 1]?.blocks.length === 1 && !!row.hidden === !!draft.rows[rowIndex + 1]?.hidden && <button type="button" onClick={() => update(value => ({ ...value, rows: combineWithNextRow(value.rows, rowIndex) }))}><Columns2 size={15} />Two columns</button>}
            {row.blocks.length < 2 && <button type="button" disabled={countHomeBlocks(draft.rows) >= MAX_HOME_BLOCKS} onClick={() => setTarget(rowIndex)}><Plus size={15} />Add to row</button>}
          </div>
          <div className="home-layout-blocks" data-columns={row.blocks.length}>{row.blocks.map((block, blockIndex) => <div key={block.id} className="home-layout-block" data-home-block={block.id} data-block-kind={block.kind}>
            <strong>{label(block)}</strong><p>{block.kind === 'capture' ? 'Your thought input and workflow controls.' : block.kind === 'projects' ? 'Recently active saved projects.' : block.kind === 'recent' ? 'Saved work you can return to.' : block.kind === 'object_list' ? 'A list of saved objects of this type.' : 'A shortcut to an existing saved item.'}</p>
            {(block.kind === 'item' || block.kind === 'object_list') && <label>Label<input aria-label={`Label for ${label(block)}`} value={block.label} maxLength={100} onChange={e => update(value => ({ ...value, rows: value.rows.map(item => ({ ...item, blocks: item.blocks.map(b => b.id === block.id ? { ...b, label: e.target.value } : b) })) }))} /></label>}
            <div className="home-layout-block-actions">
              {row.blocks.length === 2 && <button type="button" aria-label={`Move ${label(block)} ${blockIndex === 0 ? 'right' : 'left'}`} onClick={() => update(value => ({ ...value, rows: moveBlockHorizontal(value.rows, rowIndex, blockIndex, blockIndex === 0 ? 1 : -1) }))}>{blockIndex === 0 ? <ArrowRight size={15} /> : <ArrowLeft size={15} />}Swap columns</button>}
              <button type="button" aria-label={`Move ${label(block)} up`} disabled={rowIndex === 0 || !!row.hidden !== !!draft.rows[rowIndex - 1]?.hidden || (row.blocks.length === 2 && draft.rows[rowIndex - 1]?.blocks.length === 2 && draft.rows.length >= MAX_HOME_ROWS)} onClick={() => update(value => ({ ...value, rows: moveBlockVertical(value.rows, rowIndex, blockIndex, -1) }))}><ArrowUp size={15} />Up</button>
              <button type="button" aria-label={`Move ${label(block)} down`} disabled={rowIndex === draft.rows.length - 1 || !!row.hidden !== !!draft.rows[rowIndex + 1]?.hidden || (row.blocks.length === 2 && draft.rows[rowIndex + 1]?.blocks.length === 2 && draft.rows.length >= MAX_HOME_ROWS)} onClick={() => update(value => ({ ...value, rows: moveBlockVertical(value.rows, rowIndex, blockIndex, 1) }))}><ArrowDown size={15} />Down</button>
              <button type="button" className="home-layout-remove" aria-label={`Remove ${label(block)} from Home`} onClick={() => update(value => ({ ...value, rows: removeBlock(value.rows, rowIndex, blockIndex) }))}><Trash2 size={15} />Remove</button>
            </div>
          </div>)}</div>
        </section>)}
      </fieldset>
      {target !== undefined && <HomeAddBlockDialog draft={draft} targetRowIndex={target} onClose={() => setTarget(undefined)} onAdd={(block, hint) => { if (hint) setLabels(value => ({ ...value, [block.id]: hint })); update(value => ({ ...value, rows: addBlockToRows(value.rows, block, target) })); setTarget(undefined); }} />}
    </>}
  </section>;
}
