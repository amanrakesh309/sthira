import { GlobalSearchButton } from './GlobalSearchButton';
import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  ArrowRight,
  ArrowUpRight,
  BookOpen,
  ChevronDown,
  FileText,
  Folder,
  FolderPlus,
  Layers,
  LayoutGrid,
  Plus,
  Search,
  SlidersHorizontal,
} from 'lucide-react';
import {
  defaultHomeLayout,
  getHomeLayout,
  type HomeBlock,
  type HomeBlockView,
  type HomeLayoutView,
} from '../api/homeLayout';
import { UniversalInputBar, type HomeComposerWorkflow, type HomeComposerContext } from './UniversalInputBar';
import { Button } from './ui';
import { isPublicBeta, spatialCanvasEnabled } from '../releaseProfile';
import { useCreatedHighlight } from '../utils/motion';
import type {
  HomeStateView,
  RecentItemView,
  WebResearchResult,
  WebSearchMode,
  WorkspaceIndexTab,
} from '../types/sthira';

export type HomeComposerDraft = { text: string; mode: HomeComposerWorkflow; context?: HomeComposerContext };

interface HomeViewProps {
  composerDraftRef?: React.MutableRefObject<HomeComposerDraft>;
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
    scopeProjectId?: string | null,
  ) => Promise<WebResearchResult | null>;
  onStartPlan?: (
    goal: string,
    projectId?: string | null,
    templateId?: string | null,
    modelId?: string | null,
  ) => Promise<string | null>;
}

export const HomeView: React.FC<HomeViewProps> = ({
  composerDraftRef,
  registerBeforeLeave,
  homeState,
  onOpenProject,
  onOpenArtifact,
  onOpenCanvas,
  onRefresh,
  onOpenSettings,
  onOpenSearch,
  onOpenFlow,
  onNavigateWorkspaceIndex,
  onStartResearch,
  onStartPlan,
  onStartFirstUse,
  onOpenObjectCollection,
  loadStatus = 'ready',
}) => {
  const [layoutView, setLayoutView] = useState<HomeLayoutView>({
    vault_id: 'preview',
    state: { revision: 0, layout: defaultHomeLayout() },
    blocks: [],
  });
  const [vaultGeneration, setVaultGeneration] = useState(0);
  const [layoutLoading, setLayoutLoading] = useState(true);
  const [layoutError, setLayoutError] = useState('');
  const epoch = useRef(0);
  const localDraftRef = useRef<HomeComposerDraft>({ text: '', mode: 'capture' });
  const captureDraftRef = composerDraftRef ?? localDraftRef;
  const didMountHomeState = useRef(false);
  const prevHomeStateRef = useRef(homeState);
  const [recentAddedBlockId] = useCreatedHighlight();

  const savedLayout = layoutView.state.layout;
  const activeLayout = savedLayout;

  const refreshLayout = useCallback(async () => {
    const request = ++epoch.current;
    setLayoutLoading(true);
    setLayoutError('');
    try {
      const value = await getHomeLayout();
      if (request !== epoch.current) return;
      setLayoutView(value);
    } catch (error) {
      if (request === epoch.current) {
        setLayoutError(String(error));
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
      captureDraftRef.current = { text: '', mode: 'capture' };
      setVaultGeneration(current => current + 1);
      void refreshLayout();
    };
    const refreshObjects = () => {
      void refreshLayout();
    };
    window.addEventListener('sthira:vault-reset', reset);
    window.addEventListener('sthira:refresh_objects', refreshObjects);
    window.addEventListener('sthira:home-layout-changed', refreshObjects);
    return () => {
      epoch.current++;
      window.removeEventListener('sthira:vault-reset', reset);
      window.removeEventListener('sthira:refresh_objects', refreshObjects);
      window.removeEventListener('sthira:home-layout-changed', refreshObjects);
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
      void refreshLayout();
    }
  }, [homeState, refreshLayout]);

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

  const onCaptureDraftChange = useCallback((text: string, mode: HomeComposerWorkflow, expectedPreviousText?: string, context?: HomeComposerContext) => {
    // A save may finish after Home unmounts and a newer draft has been entered.
    if (expectedPreviousText !== undefined &&
        (captureDraftRef.current.text !== expectedPreviousText || captureDraftRef.current.mode !== mode ||
         (context && JSON.stringify(captureDraftRef.current.context) !== JSON.stringify(context)))) return;
    captureDraftRef.current = { text, mode, context };
  }, [captureDraftRef]);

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
        registerBeforeLeave={registerBeforeLeave}
        onProjectSelect={onOpenProject}
        onOpenArtifact={onOpenArtifact}
        onRefresh={onRefresh}
        onOpenSettings={onOpenSettings}
        projects={homeState.projects}
        onStartResearch={onStartResearch}
        onStartPlan={onStartPlan}
        initialInputVal={captureDraftRef.current.text}
        initialMode={captureDraftRef.current.mode}
        initialContext={captureDraftRef.current.context}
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
                  ? 'Capture a thought above, or use + beside Projects to create a personal project.'
                  : 'Capture a thought above, or start a research or planning workspace.'}
              </p>
            </div>
            {!isPublicBeta() && <Button
              type="button"
              variant="outline"
              icon={<Plus size={16} />}
              iconPosition="right"
              onClick={() =>
                isPublicBeta() && onStartFirstUse ? onStartFirstUse() : onOpenFlow('research')
              }
            >
              Start a project
            </Button>}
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
    const hintTitle = undefined;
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
      block.label || detail?.type_name || 'Object collection';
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

  return (
    <div className="sthira-home" aria-busy={layoutLoading}>
      <header className="home-toolbar" aria-label="Home actions">
        <span className="home-location">Workspace / Home</span>
        <div className="home-toolbar-actions">
          {onOpenSearch && <GlobalSearchButton onOpen={onOpenSearch} />}
          {!isPublicBeta() && <Button
            type="button"
            data-testid="home-model-chip"
            onClick={onOpenSettings}
            icon={<SlidersHorizontal size={16} />}
          >
            Model Settings
          </Button>}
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
        {(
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
          {(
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

        <fieldset key={vaultGeneration} className="home-rows" data-testid="home-rows"  aria-label="Home layout">
          {activeLayout.rows.map((row) => row.hidden ? null : (
            <div
              key={row.id}
              className="home-row"
              data-home-row={row.id}
              data-columns={row.blocks.length}
            >

              <div className="home-row-grid">
                {row.blocks.map((block) => (
                  <div
                    key={block.id}
                    className="home-block sthira-motion-reveal"
                    data-home-block={block.id}
                    data-block-kind={block.kind}
                    data-just-created={recentAddedBlockId === block.id ? 'true' : undefined}
                  >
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
              {'Choose Home layout in Settings to show or add sections.'}
            </p>
          </div>
        )}
      </div>


    </div>
  );
};

export default HomeView;
