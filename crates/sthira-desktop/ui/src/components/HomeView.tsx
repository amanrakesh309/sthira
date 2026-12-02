import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpRight,
  BookOpen,
  ChevronDown,
  Columns2,
  FileText,
  Folder,
  FolderPlus,
  Layers,
  LayoutGrid,
  Plus,
  Rows2,
  Search,
  Settings2,
  SlidersHorizontal,
  Trash2,
} from 'lucide-react';
import {
  defaultHomeLayout,
  getHomeLayout,
  saveHomeLayout,
  type HomeBlock,
  type HomeBlockView,
  type HomeLayout,
  type HomeLayoutView,
} from '../api/homeLayout';
import {
  addBlockToRows,
  combineWithNextRow,
  countHomeBlocks,
  HomeAddBlockDialog,
  HomeCustomizingBar,
  MAX_HOME_BLOCKS,
  MAX_HOME_ROWS,
  moveBlockHorizontal,
  moveBlockVertical,
  moveRow,
  removeBlock,
  stackRow,
} from './HomeCustomizer';
import { UniversalInputBar } from './UniversalInputBar';
import { Button } from './ui';
import { isPublicBeta, spatialCanvasEnabled } from '../releaseProfile';
import {
  animateFlipGroup,
  captureFlipRects,
  useCreatedHighlight,
} from '../utils/motion';
import type {
  HomeStateView,
  OperationalMode,
  RecentItemView,
  WebResearchResult,
  WebSearchMode,
  WorkspaceIndexTab,
} from '../types/sthira';

interface HomeViewProps {
  homeState: HomeStateView;
  onOpenProject: (projectId: string) => void;
  onOpenArtifact: (artifactId: string, projectId?: string | null) => void;
  onOpenCanvas: (canvasId?: string) => void;
  onPromoteLooseCapture?: (artifactId: string) => void;
  onRefresh: () => void;
  onOpenSearch?: () => void;
  onOpenSettings?: () => void;
  onStartFirstUse?: () => void;
  onOpenAccount?: () => void;
  onOpenFlow: (mode: 'research' | 'plan' | 'capture', initialPrompt?: string) => void;
  onNavigateWorkspaceIndex?: (tab?: WorkspaceIndexTab) => void;
  onOpenObjectCollection?: (typeId: string) => void;
  registerBeforeLeave?: (guard: (() => Promise<boolean>) | null) => void;
  loadStatus?: 'loading' | 'ready' | 'error';
  onStartResearch?: (
    query: string,
    mode: WebSearchMode,
    projectId?: string | null,
    templateId?: string | null,
    modelId?: string | null,
  ) => Promise<WebResearchResult | null>;
  onStartPlan?: (
    goal: string,
    projectId?: string | null,
    templateId?: string | null,
    modelId?: string | null,
  ) => Promise<string | null>;
}

export const HomeView: React.FC<HomeViewProps> = ({
  homeState,
  onOpenProject,
  onOpenArtifact,
  onOpenCanvas,
  onRefresh,
  onOpenSettings,
  onOpenFlow,
  onNavigateWorkspaceIndex,
  onStartResearch,
  onStartPlan,
  onStartFirstUse,
  onOpenObjectCollection,
  registerBeforeLeave,
  loadStatus = 'ready',
}) => {
  const [layoutView, setLayoutView] = useState<HomeLayoutView>({
    vault_id: 'preview',
    state: { revision: 0, layout: defaultHomeLayout() },
    blocks: [],
  });
  const [vaultGeneration, setVaultGeneration] = useState(0);
  const [layoutLoading, setLayoutLoading] = useState(true);
  const [layoutReady, setLayoutReady] = useState(false);
  const [layoutError, setLayoutError] = useState('');
  const [draft, setDraft] = useState<HomeLayout | null>(null);
  const [saving, setSaving] = useState(false);
  const [editError, setEditError] = useState('');
  const [pickerTargetRow, setPickerTargetRow] = useState<number | null | undefined>(undefined);
  const [draftLabels, setDraftLabels] = useState<Map<string, string>>(() => new Map());

  const epoch = useRef(0);
  const savingRef = useRef(false);
  const draftRef = useRef<HomeLayout | null>(null);
  draftRef.current = draft;
  const captureDraftRef = useRef<{ text: string; mode: OperationalMode }>({
    text: '',
    mode: 'capture',
  });
  const didMountHomeState = useRef(false);
  const prevHomeStateRef = useRef(homeState);
  const rowsContainerRef = useRef<HTMLFieldSetElement>(null);
  const pendingFlipRectsRef = useRef<Map<string, DOMRect> | null>(null);
  const [recentAddedBlockId, markAddedBlock] = useCreatedHighlight();

  const savedLayout = layoutView.state.layout;
  const activeLayout = draft ?? savedLayout;
  const isCustomizing = draft !== null;

  const refreshLayout = useCallback(async (replaceDraft = false) => {
    const request = ++epoch.current;
    setLayoutLoading(true);
    setLayoutError('');
    setEditError('');
    try {
      const value = await getHomeLayout();
      if (request !== epoch.current) return;
      setLayoutView(value);
      setLayoutReady(true);
      if (replaceDraft) {
        setDraft(structuredClone(value.state.layout));
      }
      setEditError('');
    } catch (error) {
      if (request === epoch.current) {
        setLayoutError(String(error));
        setLayoutReady(false);
      }
    } finally {
      if (request === epoch.current) setLayoutLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshLayout();
    const reset = () => {
      setLayoutView({
        vault_id: 'preview',
        state: { revision: 0, layout: defaultHomeLayout() },
        blocks: [],
      });
      setDraft(null);
      setPickerTargetRow(undefined);
      setSaving(false);
      savingRef.current = false;
      captureDraftRef.current = { text: '', mode: 'capture' };
      setVaultGeneration(current => current + 1);
      void refreshLayout();
    };
    const refreshObjects = () => {
      if (!draftRef.current) void refreshLayout();
    };
    window.addEventListener('sthira:vault-reset', reset);
    window.addEventListener('sthira:refresh_objects', refreshObjects);
    return () => {
      epoch.current++;
      window.removeEventListener('sthira:vault-reset', reset);
      window.removeEventListener('sthira:refresh_objects', refreshObjects);
    };
  }, [refreshLayout]);

  useEffect(() => {
    if (!didMountHomeState.current) {
      didMountHomeState.current = true;
      prevHomeStateRef.current = homeState;
      return;
    }
    if (prevHomeStateRef.current !== homeState) {
      prevHomeStateRef.current = homeState;
      if (!draftRef.current) void refreshLayout();
    }
  }, [homeState, refreshLayout]);

  const dirty = !!draft && JSON.stringify(draft) !== JSON.stringify(savedLayout);
  useEffect(() => {
    registerBeforeLeave?.(async () => {
      if (savingRef.current || dirty) {
        setEditError(
          'Save or cancel your Home customization before leaving. Your edits are still open.',
        );
        return false;
      }
      return true;
    });
    return () => registerBeforeLeave?.(null);
  }, [dirty, registerBeforeLeave]);

  const cancelCustomizer = () => {
    if (savingRef.current) return;
    setDraft(null);
    setPickerTargetRow(undefined);
    setEditError('');
    void refreshLayout();
  };

  const persistLayout = async () => {
    if (!draft || savingRef.current || !layoutReady || layoutLoading) return;
    const request = epoch.current;
    savingRef.current = true;
    setSaving(true);
    setEditError('');
    try {
      const result = await saveHomeLayout(layoutView.vault_id, layoutView.state.revision, draft);
      if (request !== epoch.current) return;
      setLayoutView(result);
      setDraft(null);
      setPickerTargetRow(undefined);
    } catch (error) {
      if (request === epoch.current) setEditError(String(error));
    } finally {
      if (request === epoch.current) {
        savingRef.current = false;
        setSaving(false);
      }
    }
  };

  const [isNewMenuOpen, setIsNewMenuOpen] = useState(false);
  const newMenuRef = useRef<HTMLDivElement>(null);
  const newButtonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!isNewMenuOpen) return;
    const closeOutside = (event: MouseEvent) => {
      if (!newMenuRef.current?.contains(event.target as Node)) setIsNewMenuOpen(false);
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setIsNewMenuOpen(false);
        newButtonRef.current?.focus();
      }
    };
    document.addEventListener('mousedown', closeOutside);
    document.addEventListener('keydown', closeOnEscape);
    return () => {
      document.removeEventListener('mousedown', closeOutside);
      document.removeEventListener('keydown', closeOnEscape);
    };
  }, [isNewMenuOpen]);

  const onCaptureDraftChange = useCallback((text: string, mode: OperationalMode) => {
    captureDraftRef.current = { text, mode };
  }, []);

  const activeProjects = homeState.projects.slice(0, 3);
  const seen = new Set<string>();
  const recentItems = (homeState.recent_items || [])
    .filter((item) => {
      if (!spatialCanvasEnabled() && item.item_type === 'Canvas') return false;
      const key = item.artifact_id || item.canvas_id || item.id;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    })
    .slice(0, 5);

  const openRecent = (item: RecentItemView) => {
    if (item.item_type === 'Canvas') onOpenCanvas(item.canvas_id || undefined);
    else if (item.artifact_id) onOpenArtifact(item.artifact_id, item.project_id || null);
    else if (item.project_id) onOpenProject(item.project_id);
  };

  const formatDate = (timestamp?: number | string | null) => {
    if (!timestamp) return 'Recent';
    const date = new Date(timestamp);
    return Number.isNaN(date.getTime())
      ? 'Recent'
      : date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  };

  const resolveBlockView = (id: string): HomeBlockView | undefined =>
    layoutView.blocks.find((entry) => entry.id === id);

  const renderBuiltInCapture = () => (
    <section aria-label="Universal input" data-guide-target="capture">
      <UniversalInputBar
        onProjectSelect={onOpenProject}
        onOpenArtifact={onOpenArtifact}
        onRefresh={onRefresh}
        onOpenFlow={onOpenFlow}
        onOpenSettings={onOpenSettings}
        projects={homeState.projects}
        onStartResearch={onStartResearch}
        onStartPlan={onStartPlan}
        initialInputVal={captureDraftRef.current.text}
        initialMode={captureDraftRef.current.mode}
        onDraftChange={onCaptureDraftChange}
      />
    </section>
  );

  const renderBuiltInProjects = () => (
    <section aria-labelledby="home-projects-title" aria-busy={loadStatus === 'loading'}>
      <div className="home-section-heading">
        <h2 data-guide-target="projects" id="home-projects-title">
          Your projects
        </h2>
        {homeState.projects.length > 0 && (
          <button
            type="button"
            data-testid="home-view-all-projects"
            className="home-text-action"
            onClick={() => onNavigateWorkspaceIndex?.('projects')}
          >
            View all projects <ArrowRight size={15} />
          </button>
        )}
      </div>
      {activeProjects.length > 0 ? (
        <div className="home-project-grid">
          {activeProjects.map((project) => (
            <button
              type="button"
              key={project.id}
              className="home-project-card sthira-motion-reveal"
              data-just-created={recentAddedBlockId === project.id ? 'true' : undefined}
              aria-label={`Open project: ${project.name}`}
              onClick={() => onOpenProject(project.id)}
            >
              <span className="home-project-heading">
                <span className="home-project-icon">
                  <Folder size={20} strokeWidth={1.6} />
                </span>
                <span className="home-project-label">
                  <span className="home-card-title" title={project.name}>
                    {project.name}
                  </span>
                  <span className="home-card-meta">
                    <span className="home-card-category" title={project.category || 'Project'}>
                      {project.category || 'Project'}
                    </span>
                    <span className="home-card-meta-separator" aria-hidden="true">
                      ·
                    </span>
                    <span className="home-card-count" data-testid="project-item-count">
                      {project.item_count} {project.item_count === 1 ? 'item' : 'items'}
                    </span>
                  </span>
                </span>
                <ArrowUpRight className="home-project-arrow" size={16} aria-hidden="true" />
              </span>
              {project.purpose && (
                <span className="home-project-description">{project.purpose}</span>
              )}
            </button>
          ))}
        </div>
      ) : (
        loadStatus === 'ready' && (
          <div className="home-empty-projects">
            <span className="home-project-icon">
              <FolderPlus size={20} strokeWidth={1.6} />
            </span>
            <div>
              <h3>No projects yet</h3>
              <p>
                {isPublicBeta()
                  ? 'Capture a thought above, or bring your knowledge into a personal project.'
                  : 'Capture a thought above, or start a research or planning workspace.'}
              </p>
            </div>
            <Button
              type="button"
              variant="outline"
              icon={<Plus size={16} />}
              iconPosition="right"
              onClick={() =>
                isPublicBeta() && onStartFirstUse ? onStartFirstUse() : onOpenFlow('research')
              }
            >
              Start a project
            </Button>
          </div>
        )
      )}
    </section>
  );

  const renderBuiltInRecent = () => (
    <section aria-labelledby="home-resume-title">
      <div className="home-section-heading">
        <h2 data-guide-target="resume" id="home-resume-title">
          Pick up where you left off
        </h2>
        {recentItems.length > 0 && (
          <button
            type="button"
            className="home-text-action"
            onClick={() => onNavigateWorkspaceIndex?.('notes')}
          >
            View all <ArrowRight size={15} />
          </button>
        )}
      </div>
      {recentItems.length > 0 ? (
        <div className="home-resume-list">
          {recentItems.map((item) => {
            const isCanvas = item.item_type === 'Canvas';
            const canOpen = isCanvas || !!item.artifact_id || !!item.project_id;
            return (
              <button
                type="button"
                key={item.id}
                className="home-resume-row sthira-motion-reveal"
                data-just-created={
                  recentAddedBlockId &&
                  (recentAddedBlockId === item.artifact_id || recentAddedBlockId === item.id)
                    ? 'true'
                    : undefined
                }
                disabled={!canOpen}
                onClick={() => openRecent(item)}
              >
                <span className="home-resume-icon">
                  {isCanvas ? <LayoutGrid size={18} /> : <FileText size={18} strokeWidth={1.6} />}
                </span>
                <span className="home-resume-copy">
                  <span className="home-card-title" title={item.title}>
                    {item.title}
                  </span>
                  {item.subtitle && <span className="home-card-meta">{item.subtitle}</span>}
                </span>
                <span className="home-continue">
                  <ArrowRight size={14} /> {isCanvas ? 'Open' : 'Continue'}
                </span>
                <span className="home-resume-date">{formatDate(item.timestamp)}</span>
              </button>
            );
          })}
        </div>
      ) : (
        loadStatus === 'ready' && (
          <div className="home-empty-resume">
            <FileText size={18} />
            <p>Your recent documents will appear here.</p>
          </div>
        )
      )}
    </section>
  );

  const renderSavedItemBlock = (
    block: Extract<HomeBlock, { kind: 'item' }>,
  ) => {
    const resolved = resolveBlockView(block.id);
    const detail = resolved?.kind === 'item' ? resolved : undefined;
    const hintTitle = draftLabels.get(block.id);
    const title = block.label || detail?.title || hintTitle || 'Unavailable item';
    const deferred = isPublicBeta() && detail?.is_object;
    const unavailable = !detail?.available || deferred;
    const open = () => {
      if (unavailable) return;
      if (block.target.kind === 'project') onOpenProject(block.target.id);
      else if (block.target.kind === 'artifact')
        onOpenArtifact(block.target.id, detail?.project_id ?? null);
      else if (block.target.kind === 'projects') onNavigateWorkspaceIndex?.('projects');
      else if (block.target.kind === 'pages') onNavigateWorkspaceIndex?.('notes');
    };
    return (
      <section className="home-saved-item-section" aria-label={title}>
        <button
          type="button"
          className="home-saved-item-card"
          disabled={unavailable}
          onClick={open}
        >
          <span className="home-saved-item-icon" aria-hidden="true">
            {detail?.object_icon ? (
              <span>{detail.object_icon}</span>
            ) : block.target.kind === 'project' || block.target.kind === 'projects' ? (
              <Folder size={18} strokeWidth={1.6} />
            ) : detail?.is_object ? (
              <Layers size={18} strokeWidth={1.6} />
            ) : (
              <FileText size={18} strokeWidth={1.6} />
            )}
          </span>
          <span className="home-saved-item-copy">
            <span className="home-saved-item-top">
              <strong className="home-saved-item-title">{title}</strong>
              <span className="home-block-type-pill">
                {detail?.type_label ||
                  (block.target.kind === 'project' ? 'Project' : 'Saved item')}
              </span>
            </span>
            <span className="home-saved-item-meta">
              {deferred
                ? 'Custom objects are deferred in the public beta'
                : detail
                  ? detail.available
                    ? detail.meta || 'Open source'
                    : 'This item is no longer available'
                  : 'Save Home to load live details'}
            </span>
          </span>
          <ArrowUpRight className="home-saved-item-arrow" size={16} aria-hidden="true" />
        </button>
      </section>
    );
  };

  const renderObjectListBlock = (
    block: Extract<HomeBlock, { kind: 'object_list' }>,
  ) => {
    const resolved = resolveBlockView(block.id);
    const detail = resolved?.kind === 'object_list' ? resolved : undefined;
    const beta = isPublicBeta();
    const heading =
      block.label || detail?.type_name || draftLabels.get(block.id) || 'Object collection';
    return (
      <section className="home-object-list-card" aria-label={heading}>
        <div className="home-object-list-header">
          <div className="home-object-list-title-group">
            <span className="home-object-list-icon" aria-hidden="true">
              {detail?.object_icon ? <span>{detail.object_icon}</span> : <Layers size={16} />}
            </span>
            <h3>{heading}</h3>
            {detail?.available && !beta && (
              <span className="home-block-count-pill">{detail.total_count}</span>
            )}
          </div>
          {!beta && detail?.available && onOpenObjectCollection && (
            <button
              type="button"
              className="home-text-action"
              onClick={() => onOpenObjectCollection(block.type_id)}
            >
              View all <ArrowRight size={14} />
            </button>
          )}
        </div>
        {beta ? (
          <p className="home-object-list-empty">
            Object collections are deferred in the public beta.
          </p>
        ) : !detail ? (
          <p className="home-object-list-empty">
            Save Home to load saved {heading} records.
          </p>
        ) : !detail.available ? (
          <p className="home-object-list-empty">
            This object type is no longer available.
          </p>
        ) : detail.items.length === 0 ? (
          <p className="home-object-list-empty">
            No saved {detail.type_name || heading} records yet.
          </p>
        ) : (
          <ul className="home-object-list-rows">
            {detail.items.map((item) => (
              <li key={item.artifact_id}>
                <button
                  type="button"
                  className="home-object-list-row"
                  onClick={() => onOpenArtifact(item.artifact_id, item.project_id)}
                >
                  <span className="home-object-list-row-main">
                    <span className="home-object-list-row-title">{item.title}</span>
                    {item.meta && (
                      <span className="home-object-list-row-meta">{item.meta}</span>
                    )}
                  </span>
                  <span className="home-object-list-row-date">
                    {formatDate(item.updated_at)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    );
  };

  const renderBlockContent = (block: HomeBlock) => {
    switch (block.kind) {
      case 'capture':
        return renderBuiltInCapture();
      case 'projects':
        return renderBuiltInProjects();
      case 'recent':
        return renderBuiltInRecent();
      case 'item':
        return renderSavedItemBlock(block);
      case 'object_list':
        return renderObjectListBlock(block);
    }
  };

  const updateDraft = useCallback(
    (updater: (current: HomeLayout) => HomeLayout, animateMove = false) => {
      if (savingRef.current || layoutLoading || !layoutReady) return;
      if (animateMove) {
        pendingFlipRectsRef.current = captureFlipRects(
          rowsContainerRef.current,
          '[data-home-block]',
          'data-home-block',
        );
      }
      setEditError('');
      setDraft((current) => (current ? updater(current) : current));
    },
    [layoutLoading, layoutReady],
  );

  useLayoutEffect(() => {
    const rects = pendingFlipRectsRef.current;
    if (!rects) return;
    pendingFlipRectsRef.current = null;
    return animateFlipGroup(rowsContainerRef.current, '[data-home-block]', 'data-home-block', rects);
  }, [draft]);

  const totalBlocks = countHomeBlocks(activeLayout.rows);

  return (
    <div className="sthira-home" data-home-customizing={isCustomizing ? 'true' : 'false'}>
      <header className="home-toolbar" aria-label="Home actions">
        <span className="home-location">Workspace / Home</span>
        <div className="home-toolbar-actions">
          <Button
            type="button"
            disabled={layoutLoading || isCustomizing}
            icon={<Settings2 size={16} />}
            onClick={() => {
              setEditError('');
              setDraft(structuredClone(savedLayout));
            }}
          >
            Customize Home
          </Button>
          {onStartFirstUse && (
            <Button type="button" onClick={onStartFirstUse}>
              First outcome guide
            </Button>
          )}
          <Button
            type="button"
            data-testid="home-model-chip"
            onClick={onOpenSettings}
            icon={<SlidersHorizontal size={16} />}
          >
            Model Settings
          </Button>
          <div ref={newMenuRef} className="home-new">
            <button
              ref={newButtonRef}
              type="button"
              className="sthira-button-primary home-new-trigger"
              aria-expanded={isNewMenuOpen}
              aria-controls="home-new-options"
              onClick={() => setIsNewMenuOpen((open) => !open)}
            >
              <Plus size={16} /> New <ChevronDown size={14} />
            </button>
            {isNewMenuOpen && (
              <div
                id="home-new-options"
                className="home-new-options sthira-popover sthira-motion-popover"
                aria-label="Create new"
              >
                {(
                  [
                    ['capture', 'New Note', FileText],
                    ['research', 'New Research', Search],
                    ['plan', 'New Plan', BookOpen],
                  ] as const
                )
                  .filter(([mode]) => !isPublicBeta() || mode === 'capture')
                  .map(([mode, label, Icon]) => (
                    <button
                      key={mode}
                      type="button"
                      onClick={() => {
                        setIsNewMenuOpen(false);
                        onOpenFlow(mode);
                      }}
                    >
                      <Icon size={16} /> {label}
                    </button>
                  ))}
              </div>
            )}
          </div>
        </div>
      </header>

      <div className="home-content">
        {isCustomizing ? (
          <HomeCustomizingBar
            draft={draft}
            canSave={layoutReady}
            saving={saving}
            loading={layoutLoading}
            error={editError || layoutError}
            onAddSection={() => setPickerTargetRow(null)}
            onReset={() => setDraft(defaultHomeLayout())}
            onCancel={cancelCustomizer}
            onSave={() => void persistLayout()}
            onReload={() => void refreshLayout(true)}
          />
        ) : (
          layoutError && (
            <div className="home-layout-error">
              <p role="alert">
                Couldn’t load your custom Home. Your saved layout has not been changed.
              </p>
              <button type="button" onClick={() => void refreshLayout()}>
                Retry Home layout
              </button>
            </div>
          )
        )}

        <section className="home-hero" aria-labelledby="home-title">
          {isCustomizing ? (
            <div className="home-hero-editor">
              <label>
                Home title
                <input
                  disabled={saving || layoutLoading || !layoutReady}
                  aria-label="Home title"
                  maxLength={100}
                  value={draft.title}
                  onChange={(e) =>
                    updateDraft((cur) => ({ ...cur, title: e.target.value }))
                  }
                />
              </label>
              <label>
                Description (optional)
                <input
                  disabled={saving || layoutLoading || !layoutReady}
                  aria-label="Home description"
                  maxLength={240}
                  placeholder="Optional short note under your Home heading"
                  value={draft.description}
                  onChange={(e) =>
                    updateDraft((cur) => ({ ...cur, description: e.target.value }))
                  }
                />
              </label>
            </div>
          ) : (
            <>
              <h1 id="home-title">{activeLayout.title}</h1>
              {activeLayout.description && (
                <p className="home-subtitle">{activeLayout.description}</p>
              )}
            </>
          )}
        </section>

        {loadStatus === 'error' && (
          <div className="home-load-notice">
            <p role="alert">
              Couldn’t load your workspace. Your saved work is still in the vault.
            </p>
            <Button type="button" onClick={onRefresh}>
              Try again
            </Button>
          </div>
        )}
        {loadStatus === 'loading' && (
          <p className="sthira-muted" role="status">
            Loading your workspace…
          </p>
        )}

        <fieldset ref={rowsContainerRef} key={vaultGeneration} className="home-rows" data-testid="home-rows" disabled={isCustomizing && (saving || layoutLoading || !layoutReady)} aria-label="Home layout">
          {activeLayout.rows.map((row, rowIndex) => !isCustomizing && row.hidden ? null : (
            <div
              key={row.id}
              className="home-row"
              data-home-row={row.id}
              data-columns={row.blocks.length}
            >
              {isCustomizing && (
                <div className="home-row-controls" role="region" aria-label={`Row ${rowIndex + 1} arrangement`}>
                  <label className="home-row-visibility"><input type="checkbox" aria-label={`Show row ${rowIndex + 1} on Home`} checked={!row.hidden} onChange={event => {
                    const hidden = !event.target.checked;
                    updateDraft(cur => ({...cur, rows:cur.rows.map(r => r.id === row.id ? {...r, hidden} : r)}));
                  }}/>Show on Home</label>
                  <span className="home-row-badge">
                    Row {rowIndex + 1} · {row.blocks.length === 2 ? 'Two columns' : 'Full width'}
                  </span>
                  <div className="home-row-buttons">
                    {row.blocks.length === 2 && (
                      <button
                        type="button"
                        className="home-row-action"
                        disabled={activeLayout.rows.length >= MAX_HOME_ROWS}
                        onClick={() =>
                          updateDraft((cur) => ({
                            ...cur,
                            rows: stackRow(cur.rows, rowIndex),
                          }), true)
                        }
                      >
                        <Rows2 size={14} /> Stack
                      </button>
                    )}
                    {row.blocks.length === 1 &&
                      activeLayout.rows[rowIndex + 1]?.blocks.length === 1 && !!row.hidden === !!activeLayout.rows[rowIndex + 1]?.hidden && (
                        <button
                          type="button"
                          className="home-row-action"
                          onClick={() =>
                            updateDraft((cur) => ({
                              ...cur,
                              rows: combineWithNextRow(cur.rows, rowIndex),
                            }), true)
                          }
                        >
                          <Columns2 size={14} /> Two columns
                        </button>
                      )}
                    {row.blocks.length === 1 && totalBlocks < MAX_HOME_BLOCKS && (
                      <button
                        type="button"
                        className="home-row-action"
                        onClick={() => setPickerTargetRow(rowIndex)}
                      >
                        <Plus size={14} /> Add item
                      </button>
                    )}
                    <button
                      type="button"
                      className="home-icon-ctrl"
                      aria-label={`Move row ${rowIndex + 1} up`}
                      disabled={rowIndex === 0}
                      onClick={() =>
                        updateDraft((cur) => ({
                          ...cur,
                          rows: moveRow(cur.rows, rowIndex, rowIndex - 1),
                        }), true)
                      }
                    >
                      <ArrowUp size={14} />
                    </button>
                    <button
                      type="button"
                      className="home-icon-ctrl"
                      aria-label={`Move row ${rowIndex + 1} down`}
                      disabled={rowIndex === activeLayout.rows.length - 1}
                      onClick={() =>
                        updateDraft((cur) => ({
                          ...cur,
                          rows: moveRow(cur.rows, rowIndex, rowIndex + 1),
                        }), true)
                      }
                    >
                      <ArrowDown size={14} />
                    </button>
                  </div>
                </div>
              )}

              <div className="home-row-grid">
                {row.blocks.map((block, blockIndex) => (
                  <div
                    key={block.id}
                    className="home-block sthira-motion-reveal"
                    data-home-block={block.id}
                    data-block-kind={block.kind}
                    data-just-created={recentAddedBlockId === block.id ? 'true' : undefined}
                  >
                    {isCustomizing && (
                      <div className="home-block-controls">
                        <div className="home-block-edit-meta">
                          {(block.kind === 'item' || block.kind === 'object_list') && (
                            <input
                              className="home-block-label-input"
                              aria-label={`Label for block ${blockIndex + 1} in row ${rowIndex + 1}`}
                              maxLength={100}
                              placeholder="Optional section label"
                              value={block.label}
                              onChange={(e) => {
                                const val = e.target.value;
                                updateDraft((cur) => ({
                                  ...cur,
                                  rows: cur.rows.map((r, rIdx) =>
                                    rIdx === rowIndex
                                      ? {
                                          ...r,
                                          blocks: r.blocks.map((b, bIdx) =>
                                            bIdx === blockIndex &&
                                            (b.kind === 'item' || b.kind === 'object_list')
                                              ? { ...b, label: val }
                                              : b,
                                          ),
                                        }
                                      : r,
                                  ),
                                }));
                              }}
                            />
                          )}
                          {block.kind === 'object_list' && (
                            <select
                              className="home-block-limit-select"
                              aria-label={`Items shown for ${block.label || 'object list'} in row ${rowIndex + 1}`}
                              value={block.limit}
                              onChange={(e) => {
                                const limit = Number(e.target.value);
                                updateDraft((cur) => ({
                                  ...cur,
                                  rows: cur.rows.map((r, rIdx) =>
                                    rIdx === rowIndex
                                      ? {
                                          ...r,
                                          blocks: r.blocks.map((b, bIdx) =>
                                            bIdx === blockIndex && b.kind === 'object_list'
                                              ? { ...b, limit }
                                              : b,
                                          ),
                                        }
                                      : r,
                                  ),
                                }));
                              }}
                            >
                              <option value={3}>3 items</option>
                              <option value={5}>5 items</option>
                              <option value={8}>8 items</option>
                            </select>
                          )}
                          {block.kind !== 'item' && block.kind !== 'object_list' && (
                            <span className="home-block-kind-label">
                              {block.kind === 'capture'
                                ? 'Capture and ask'
                                : block.kind === 'projects'
                                  ? 'Your projects'
                                  : 'Recent work'}
                            </span>
                          )}
                        </div>
                        <div className="home-block-buttons">
                          {row.blocks.length === 2 && (
                            <>
                              <button
                                type="button"
                                className="home-icon-ctrl"
                                title="Move left"
                                aria-label={`Move column ${blockIndex + 1} left in row ${rowIndex + 1}`}
                                disabled={blockIndex === 0}
                                onClick={() =>
                                  updateDraft((cur) => ({
                                    ...cur,
                                    rows: moveBlockHorizontal(cur.rows, rowIndex, blockIndex, -1),
                                  }), true)
                                }
                              >
                                <ArrowLeft size={14} />
                              </button>
                              <button
                                type="button"
                                className="home-icon-ctrl"
                                title="Move right"
                                aria-label={`Move column ${blockIndex + 1} right in row ${rowIndex + 1}`}
                                disabled={blockIndex === 1}
                                onClick={() =>
                                  updateDraft((cur) => ({
                                    ...cur,
                                    rows: moveBlockHorizontal(cur.rows, rowIndex, blockIndex, 1),
                                  }), true)
                                }
                              >
                                <ArrowRight size={14} />
                              </button>
                            </>
                          )}
                          <button
                            type="button"
                            className="home-icon-ctrl"
                            title="Move up"
                            aria-label={`Move block ${blockIndex + 1} up from row ${rowIndex + 1}`}
                            disabled={rowIndex === 0 || !!row.hidden !== !!activeLayout.rows[rowIndex - 1]?.hidden || (activeLayout.rows.length >= MAX_HOME_ROWS && row.blocks.length === 2 && activeLayout.rows[rowIndex - 1]?.blocks.length === 2)}
                            onClick={() =>
                              updateDraft((cur) => ({
                                ...cur,
                                rows: moveBlockVertical(cur.rows, rowIndex, blockIndex, -1),
                              }), true)
                            }
                          >
                            <ArrowUp size={14} />
                          </button>
                          <button
                            type="button"
                            className="home-icon-ctrl"
                            title="Move down"
                            aria-label={`Move block ${blockIndex + 1} down from row ${rowIndex + 1}`}
                            disabled={rowIndex === activeLayout.rows.length - 1 || !!row.hidden !== !!activeLayout.rows[rowIndex + 1]?.hidden || (activeLayout.rows.length >= MAX_HOME_ROWS && row.blocks.length === 2 && activeLayout.rows[rowIndex + 1]?.blocks.length === 2)}
                            onClick={() =>
                              updateDraft((cur) => ({
                                ...cur,
                                rows: moveBlockVertical(cur.rows, rowIndex, blockIndex, 1),
                              }), true)
                            }
                          >
                            <ArrowDown size={14} />
                          </button>
                          <button
                            type="button"
                            className="home-remove-ctrl"
                            aria-label={`Remove from Home: ${block.kind === 'item' || block.kind === 'object_list' ? block.label || block.kind : block.kind} (row ${rowIndex + 1} block ${blockIndex + 1})`}
                            onClick={() => {
                              updateDraft((cur) => ({
                                ...cur,
                                rows: removeBlock(cur.rows, rowIndex, blockIndex),
                              }), true);
                            }}
                          >
                            <Trash2 size={14} />
                            <span>Remove from Home</span>
                          </button>
                        </div>
                      </div>
                    )}
                    {renderBlockContent(block)}
                  </div>
                ))}
              </div>
            </div>
          ))}
        </fieldset>

        {activeLayout.rows.every(row => row.hidden) && (
          <div className="home-empty-layout">
            <p className="home-customizer-note">
              Your Home has no visible blocks.{' '}
              {isCustomizing
                ? 'Show a row, add a section or reset the layout above.'
                : 'Choose Customize Home to show or add sections.'}
            </p>
            {isCustomizing && (
              <button
                type="button"
                className="sthira-button-secondary"
                onClick={() => setPickerTargetRow(null)}
              >
                <Plus size={15} /> Add section
              </button>
            )}
          </div>
        )}
      </div>

      {isCustomizing && pickerTargetRow !== undefined && (
        <HomeAddBlockDialog
          draft={draft}
          targetRowIndex={pickerTargetRow}
          onClose={() => setPickerTargetRow(undefined)}
          onAdd={(block, labelHint) => {
            if (labelHint) {
              setDraftLabels((prev) => new Map(prev).set(block.id, labelHint));
            }
            markAddedBlock(block.id);
            updateDraft((cur) => ({
              ...cur,
              rows: addBlockToRows(cur.rows, block, pickerTargetRow),
            }), true);
            setPickerTargetRow(undefined);
          }}
        />
      )}
    </div>
  );
};

export default HomeView;
