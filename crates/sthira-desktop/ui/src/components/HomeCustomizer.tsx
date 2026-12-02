import { createPortal } from 'react-dom';
import { useEffect, useRef, useState } from 'react';
import {
  Check,
  FileText,
  Folder,
  Layers,
  Plus,
  RotateCcw,
  Search,
  Sparkles,
  X,
} from 'lucide-react';
import {
  type HomeBlock,
  type HomeLayout,
  type HomeRow,
} from '../api/homeLayout';
import { searchConnectionTargets } from '../api/connections';
import { getObjectTypeCounts, listObjectTypes } from '../api/ipc';
import { isPublicBeta } from '../releaseProfile';
import { useDialogFocus } from '../hooks/useDialogFocus';
import type { ObjectType, WorkspaceEntity } from '../types/sthira';
import '../styles/home-customization.css';

export const MAX_HOME_ROWS = 16;
export const MAX_HOME_BLOCKS = 24;

export function countHomeBlocks(rows: HomeRow[]): number {
  return rows.reduce((total, row) => total + row.blocks.length, 0);
}

export function blockLabel(block: HomeBlock): string {
  switch (block.kind) {
    case 'capture':
      return 'Capture and ask';
    case 'projects':
      return 'Your projects';
    case 'recent':
      return 'Recent work';
    case 'item':
      return block.label || 'Saved item';
    case 'object_list':
      return block.label || 'Object list';
  }
}

export function moveRow(rows: HomeRow[], from: number, to: number): HomeRow[] {
  if (from === to || to < 0 || to >= rows.length) return rows;
  const next = [...rows];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  return next;
}

export function moveBlockHorizontal(
  rows: HomeRow[],
  rowIndex: number,
  blockIndex: number,
  delta: -1 | 1,
): HomeRow[] {
  const row = rows[rowIndex];
  if (!row || row.blocks.length !== 2) return rows;
  const target = blockIndex + delta;
  if (target < 0 || target >= row.blocks.length) return rows;
  const blocks = [...row.blocks];
  const [item] = blocks.splice(blockIndex, 1);
  blocks.splice(target, 0, item);
  return rows.map((current, index) => (index === rowIndex ? { ...current, blocks } : current));
}

export function moveBlockVertical(
  rows: HomeRow[],
  rowIndex: number,
  blockIndex: number,
  delta: -1 | 1,
): HomeRow[] {
  const targetRow = rowIndex + delta;
  if (targetRow < 0 || targetRow >= rows.length) return rows;
  const sourceRow = rows[rowIndex];
  const moved = sourceRow?.blocks[blockIndex];
  if (!moved) return rows;

  const destination = rows[targetRow];
  if (!!sourceRow.hidden !== !!destination.hidden) return rows;
  if (sourceRow.blocks.length === 2 && destination.blocks.length === 2 && rows.length >= MAX_HOME_ROWS) return rows;
  const next = rows.map((row) => ({ ...row, blocks: [...row.blocks] }));
  if (sourceRow.blocks.length === 1 && destination.blocks.length === 1) {
    // Adjacent single-block rows swap cleanly when moving up or down.
    const [a] = next.splice(rowIndex, 1);
    next.splice(targetRow, 0, a);
    return next;
  }

  // Extract from current row first.
  next[rowIndex].blocks.splice(blockIndex, 1);
  if (destination.blocks.length < 2) {
    next[targetRow].blocks.push(moved);
  } else {
    const newRow: HomeRow = { id: crypto.randomUUID(), blocks: [moved], hidden: sourceRow.hidden };
    const insertAt = delta < 0 ? targetRow : targetRow + 1;
    next.splice(insertAt, 0, newRow);
  }
  return next.filter((row) => row.blocks.length > 0);
}

export function stackRow(rows: HomeRow[], rowIndex: number): HomeRow[] {
  const row = rows[rowIndex];
  if (!row || row.blocks.length !== 2 || rows.length >= MAX_HOME_ROWS) return rows;
  const [first, second] = row.blocks;
  const next = [...rows];
  next.splice(
    rowIndex,
    1,
    { ...row, blocks: [first] },
    { id: crypto.randomUUID(), blocks: [second], hidden: row.hidden },
  );
  return next;
}

export function combineWithNextRow(rows: HomeRow[], rowIndex: number): HomeRow[] {
  const first = rows[rowIndex];
  const second = rows[rowIndex + 1];
  if (!first || !second || first.blocks.length !== 1 || second.blocks.length !== 1 || !!first.hidden !== !!second.hidden) return rows;
  const next = [...rows];
  next.splice(rowIndex, 2, {
    ...first,
    blocks: [first.blocks[0], second.blocks[0]],
  });
  return next;
}

export function removeBlock(rows: HomeRow[], rowIndex: number, blockIndex: number): HomeRow[] {
  const next = rows
    .map((row, idx) =>
      idx === rowIndex
        ? { ...row, blocks: row.blocks.filter((_, bIdx) => bIdx !== blockIndex) }
        : row,
    )
    .filter((row) => row.blocks.length > 0);
  return next;
}

export function addBlockToRows(
  rows: HomeRow[],
  block: HomeBlock,
  targetRowIndex: number | null,
): HomeRow[] {
  if (countHomeBlocks(rows) >= MAX_HOME_BLOCKS) return rows;
  if (
    targetRowIndex !== null &&
    rows[targetRowIndex] &&
    rows[targetRowIndex].blocks.length < 2
  ) {
    return rows.map((row, index) =>
      index === targetRowIndex ? { ...row, blocks: [...row.blocks, block] } : row,
    );
  }
  if (rows.length >= MAX_HOME_ROWS) return rows;
  return [...rows, { id: crypto.randomUUID(), blocks: [block] }];
}

interface BarProps {
  draft: HomeLayout;
  canSave: boolean;
  saving: boolean;
  loading: boolean;
  error: string;
  onAddSection: () => void;
  onReset: () => void;
  onCancel: () => void;
  onSave: () => void;
  onReload: () => void;
}

export function HomeCustomizingBar({
  draft,
  canSave,
  saving,
  loading,
  error,
  onAddSection,
  onReset,
  onCancel,
  onSave,
  onReload,
}: BarProps) {
  const blockCount = countHomeBlocks(draft.rows);
  return (
    <section className="home-customize-bar" aria-label="Home customization controls">
      <div className="home-customize-summary">
        <strong>Customizing Home</strong>
        <span>
          Arrange rows as full-width stacks or two columns ({blockCount}/{MAX_HOME_BLOCKS} blocks).
          Removing a block never deletes your saved items.
        </span>
      </div>
      <div className="home-customize-actions">
        <button
          type="button"
          className="sthira-button-secondary"
          disabled={saving || loading || !canSave || blockCount >= MAX_HOME_BLOCKS || draft.rows.length >= MAX_HOME_ROWS}
          onClick={onAddSection}
        >
          <Plus size={15} />
          Add section
        </button>
        <button
          type="button"
          className="sthira-button-secondary home-reset-layout"
          disabled={saving || loading}
          onClick={onReset}
        >
          <RotateCcw size={15} />
          Reset layout
        </button>
        <button
          type="button"
          className="sthira-button-secondary"
          disabled={saving}
          onClick={onCancel}
        >
          Cancel
        </button>
        <button
          type="button"
          className="sthira-button-primary"
          disabled={saving || loading || !canSave || !draft.title.trim()}
          onClick={onSave}
        >
          {saving ? 'Saving…' : 'Save Home'}
        </button>
      </div>
      {error && (
        <div className="home-customizer-error" role="alert">
          <p>{error}</p>
          <button
            type="button"
            disabled={saving || loading}
            onClick={onReload}
          >
            Discard edits and reload saved Home
          </button>
        </div>
      )}
    </section>
  );
}

interface PickerProps {
  draft: HomeLayout;
  targetRowIndex: number | null;
  onClose: () => void;
  onAdd: (block: HomeBlock, labelHint?: string) => void;
}

export function HomeAddBlockDialog({ draft, targetRowIndex, onClose, onAdd }: PickerProps) {
  const panel = useRef<HTMLDivElement>(null);
  useDialogFocus(true, panel, onClose);
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<WorkspaceEntity[]>([]);
  const [searching, setSearching] = useState(true);
  const [searchError, setSearchError] = useState('');
  const [types, setTypes] = useState<ObjectType[]>([]);
  const [counts, setCounts] = useState<Map<string, number>>(() => new Map());
  const [typeError, setTypeError] = useState('');
  const [objectArtifactIds, setObjectArtifactIds] = useState<Set<string>>(() => new Set());
  const [listLimit, setListLimit] = useState<number>(5);

  const beta = isPublicBeta();
  const hasBuiltIn = (kind: 'capture' | 'projects' | 'recent') =>
    draft.rows.some((row) => row.blocks.some((b) => b.kind === kind));

  useEffect(() => {
    let alive = true;
    if (!beta) {
      Promise.all([listObjectTypes(), getObjectTypeCounts()])
        .then(([loadedTypes, loadedCounts]) => {
          if (!alive) return;
          setTypes(loadedTypes);
          setCounts(new Map(Object.entries(loadedCounts)));
        })
        .catch(() => {
          if (alive) setTypeError('Couldn’t load object types right now.');
        });
    }
    return () => {
      alive = false;
    };
  }, [beta]);

  useEffect(() => {
    let alive = true;
    setSearching(true);
    setSearchError('');
    const timer = setTimeout(() => {
      void searchConnectionTargets(query.trim())
        .then((items) => {
          if (!alive) return;
          setResults(items);
          if (beta && types.length === 0) {
            setObjectArtifactIds(new Set());
          } else {
            const typeNames = new Set(types.map((t) => t.display_name.toLowerCase()));
            const objIds = new Set<string>();
            for (const item of items) {
              if (
                item.kind === 'artifact' &&
                !['Page', 'Source', 'Snippet'].includes(item.type_label) &&
                (typeNames.size === 0 || typeNames.has(item.type_label.toLowerCase()))
              ) {
                objIds.add(item.id);
              }
            }
            setObjectArtifactIds(objIds);
          }
        })
        .catch(() => {
          if (alive) setSearchError('Couldn’t search saved items. Try again.');
        })
        .finally(() => {
          if (alive) setSearching(false);
        });
    }, 150);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [query, beta, types]);

  const visibleResults = beta
    ? results.filter(
        (item) =>
          item.kind === 'project' ||
          (['Page', 'Source', 'Snippet'].includes(item.type_label) &&
            !objectArtifactIds.has(item.id)),
      )
    : results;

  const builtInSections: Array<{
    kind: 'capture' | 'projects' | 'recent';
    title: string;
    detail: string;
  }> = [
    { kind: 'capture', title: 'Capture and ask', detail: 'Quick capture, ask, and mode bar' },
    { kind: 'projects', title: 'Your projects', detail: 'Active personal projects grid' },
    { kind: 'recent', title: 'Pick up where you left off', detail: 'Recent pages and work' },
  ];

  const headingTitle = targetRowIndex !== null ? 'Add item beside row block' : 'Add to Home';

  return createPortal(
    <div className="home-customizer-backdrop sthira-motion-backdrop">
      <div
        ref={panel}
        className="home-picker-dialog sthira-motion-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="home-picker-title"
      >
        <header>
          <div>
            <h2 id="home-picker-title">{headingTitle}</h2>
            <p>
              Choose an object-type list, a saved page/project/object, or a Home section. Removing
              a block keeps the source item intact.
            </p>
          </div>
          <button
            type="button"
            className="home-icon-button"
            aria-label="Close Add to Home"
            onClick={onClose}
          >
            <X size={18} />
          </button>
        </header>
        <div className="home-picker-body">
          {!beta && (
            <section className="home-picker-group" aria-labelledby="picker-type-lists">
              <div className="home-picker-group-header">
                <div>
                  <h3 id="picker-type-lists">Object-type list</h3>
                  <p>Show recent saved records of a chosen type with a View all shortcut.</p>
                </div>
                <label className="home-limit-select">
                  Items shown
                  <select
                    aria-label="Items shown per object list"
                    value={listLimit}
                    onChange={(e) => setListLimit(Number(e.target.value))}
                  >
                    <option value={3}>3</option>
                    <option value={5}>5</option>
                    <option value={8}>8</option>
                  </select>
                </label>
              </div>
              {typeError && <p className="home-picker-status">{typeError}</p>}
              <div className="home-picker-type-grid">
                {types.map((type) => (
                  <button
                    key={type.id}
                    type="button"
                    className="home-picker-type-btn"
                    onClick={() =>
                      onAdd(
                        {
                          kind: 'object_list',
                          id: crypto.randomUUID(),
                          type_id: type.id,
                          label: '',
                          limit: listLimit,
                        },
                        type.display_name,
                      )
                    }
                  >
                    <span className="home-picker-type-name">
                      <span aria-hidden="true">{type.icon || '📄'}</span>
                      <strong>{type.display_name}</strong>
                      <small>{counts.get(type.id) ?? 0} saved</small>
                    </span>
                    <span className="home-picker-add-tag">
                      <Plus size={14} /> Add list
                    </span>
                  </button>
                ))}
              </div>
            </section>
          )}

          <section className="home-picker-group" aria-labelledby="picker-saved-items">
            <div className="home-picker-group-header">
              <div>
                <h3 id="picker-saved-items">Saved item</h3>
                <p>Link directly to one saved page, project, or individual custom object.</p>
              </div>
            </div>
            <label className="home-picker-search">
              <Search size={15} aria-hidden="true" />
              <input
                type="search"
                aria-label="Find a saved page, project or object"
                placeholder="Find a saved page, project or object…"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </label>
            {searching && <p className="home-picker-status" role="status">Searching saved items…</p>}
            {searchError && <p className="home-customizer-error" role="alert">{searchError}</p>}
            {!searching && !searchError && visibleResults.length === 0 && (
              <p className="home-picker-status">No matching saved items found.</p>
            )}
            <ul className="home-destination-results">
              {visibleResults.map((item) => (
                <li key={`${item.kind}:${item.id}`}>
                  <button
                    type="button"
                    onClick={() =>
                      onAdd(
                        {
                          kind: 'item',
                          id: crypto.randomUUID(),
                          target: { kind: item.kind, id: item.id },
                          label: '',
                        },
                        item.title,
                      )
                    }
                  >
                    <span className="home-picker-result-copy">
                      {item.kind === 'project' ? (
                        <Folder size={16} />
                      ) : ['Page', 'Source', 'Snippet'].includes(item.type_label) ? (
                        <FileText size={16} />
                      ) : (
                        <Layers size={16} />
                      )}
                      <span>
                        <strong>{item.title}</strong>
                        <small>{item.type_label}</small>
                      </span>
                    </span>
                    <span className="home-picker-add-tag">
                      <Plus size={14} /> Add item
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </section>

          <section className="home-picker-group" aria-labelledby="picker-builtin-sections">
            <div className="home-picker-group-header">
              <div>
                <h3 id="picker-builtin-sections">Home sections</h3>
                <p>Core sections appear once on Home.</p>
              </div>
            </div>
            <div className="home-picker-type-grid">
              {builtInSections.map((sec) => {
                const present = hasBuiltIn(sec.kind);
                return (
                  <button
                    key={sec.kind}
                    type="button"
                    disabled={present}
                    className="home-picker-type-btn"
                    onClick={() =>
                      onAdd(
                        {
                          kind: sec.kind,
                          id: crypto.randomUUID(),
                        } as HomeBlock,
                        sec.title,
                      )
                    }
                  >
                    <span className="home-picker-type-name">
                      <Sparkles size={15} />
                      <strong>{sec.title}</strong>
                      <small>{sec.detail}</small>
                    </span>
                    <span className="home-picker-add-tag">
                      {present ? (
                        <>
                          <Check size={14} /> On Home
                        </>
                      ) : (
                        <>
                          <Plus size={14} /> Add section
                        </>
                      )}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>
        </div>
        <footer>
          <button type="button" className="sthira-button-secondary" onClick={onClose}>
            Done
          </button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
