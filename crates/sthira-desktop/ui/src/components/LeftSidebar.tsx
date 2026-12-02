import { isPublicBeta, spatialCanvasEnabled } from '../releaseProfile';
import { useAgentTasks } from '../context/AgentTasksContext';
import { openAgentTasks, isAgentActive } from '../api/workspaceAgent';
import { emitItemCreated, useCreatedHighlight } from '../utils/motion';
import React, { useState, useEffect, useRef } from 'react';
import {
  Folder,
  FolderOpen,
  FileText,
  LayoutGrid,
  Plus,
  ChevronRight,
  Home,
  Search,
  SlidersHorizontal,
  User,
  PanelLeftClose,
  PanelLeft,
  Share2,
  Trash2,
  MoreHorizontal,
  Pin,
  Copy,
  Edit3,
  Settings2,
  Compass,
  Sprout,
  BookOpen,
  ListTodo,
  HardDrive,
  CircleHelp,
  ArrowUpRight,
  Info,
  X,
  Users,
  Activity,
} from 'lucide-react';
import {
  getWorkspaceTree,
  createPage,
  createProject,
  listObjectTypes,
  getObjectTypeCounts,
  duplicateProject,
  renameProject,
  renameArtifact,
  getSidebarItems,
  togglePin,
  getProviderCatalog,
} from '../api/ipc';
import type { OwnershipTransferView, WorkspaceSummary } from '../api/workspaces';
import type { GoogleSession } from './AccountModal';
import { WorkspaceSwitcher } from './WorkspaceSwitcher';
import type { TeamWorkspaceTab } from './TeamWorkspaceView';
import { ProjectDeletionModal } from './ProjectDeletionModal';
import { AddToProjectModal } from './AddToProjectModal';
import { PageActionMenu } from './PageActionMenu';
import { ThemeToggle } from './ThemeToggle';
import { useWorkflowSettings } from '../hooks/useWorkflowSettings';
import { isWorkflowReady, openWorkflowSettings } from '../api/workflowSettings';
import type {
  WorkspaceTree,
  ObjectType,
  SidebarItemsResponse,
  WorkspaceIndexTab,
  ProviderEntry,
  ExplorePlanTab,
} from '../types/sthira';

interface LeftSidebarProps {
  activeProjectId?: string | null;
  activeArtifactId?: string | null;
  activeCanvasId?: string | null;
  activeObjectTypeId?: string | null;
  currentView:
    | 'home'
    | 'focus'
    | 'project'
    | 'canvas'
    | 'objects'
    | 'graph'
    | 'memory'
    | 'agent'
    | 'workspace_index'
    | 'scheduled_topics'
    | 'explore_plan';
  onNavigateHome: () => void;
  onNavigateGraph: () => void;
  onNavigateAgent?: () => void;
  onNavigateMemory?: () => void;
  onNavigateWorkspaceIndex?: (tab?: WorkspaceIndexTab) => void;
  /** Opens the Explore & Plan tabbed workspace in the center workspace. */
  onNavigateExplorePlan?: (tab?: ExplorePlanTab) => void;
  /** Backward-compatible alias for onNavigateExplorePlan. */
  onNavigateScheduledTopics?: () => void;
  /** Optional catalog providers list (e.g. for testing or controlled injection). */
  providers?: ProviderEntry[];
  onOpenProject: (projectId: string) => void;
  onOpenArtifact: (artifactId: string, projectId?: string | null) => void;
  onOpenCanvas: (canvasId?: string, projectId?: string) => void;
  onOpenObjectCollection?: (typeId: string) => void;
  onOpenCreateObjectType?: () => void;
  /** Phase 16: Opens the Object Type & Template Manager modal. */
  onOpenObjectTypeManager?: () => void;
  onOpenSearch: () => void;
  onOpenSettings: () => void;
  onOpenAccount: () => void;
  onOpenHelp?: () => void;
  onOpenTour?: () => void;
  isCollapsed: boolean;
  onToggleCollapse: () => void;
  refreshTrigger?: number;
  realtimeTitleUpdate?: { id: string; title: string } | null;
  onArtifactRenamed?: (id: string, newTitle: string) => void;
  activeWorkspace?: WorkspaceSummary | null;
  workspaces?: WorkspaceSummary[];
  incomingTransfers?: OwnershipTransferView[];
  googleSession?: GoogleSession | null;
  workspacesLoading?: boolean;
  teamWorkspaceTab?: TeamWorkspaceTab;
  onSelectTeamTab?: (tab: TeamWorkspaceTab) => void;
  onSelectPersonal?: () => void;
  onSelectWorkspace?: (workspace: WorkspaceSummary) => void;
  onOpenCreateWorkspace?: () => void;
  onOpenJoinWorkspace?: () => void;
  onRefreshWorkspaces?: () => void;
}

export const LeftSidebar: React.FC<LeftSidebarProps> = ({
  activeProjectId,
  activeArtifactId,
  activeCanvasId,
  activeObjectTypeId,
  currentView,
  onNavigateHome,
  onNavigateGraph,
  onNavigateMemory,
  onNavigateAgent,
  onNavigateWorkspaceIndex,
  onNavigateExplorePlan,
  onNavigateScheduledTopics,
  providers: providersProp,
  onOpenProject,
  onOpenArtifact,
  onOpenCanvas,
  onOpenObjectCollection,
  onOpenCreateObjectType,
  onOpenObjectTypeManager,
  onOpenSearch,
  onOpenSettings,
  onOpenAccount,
  onOpenHelp,
  onOpenTour,
  isCollapsed,
  onToggleCollapse,
  refreshTrigger,
  realtimeTitleUpdate,
  onArtifactRenamed,
  activeWorkspace = null,
  workspaces = [],
  incomingTransfers = [],
  googleSession = null,
  workspacesLoading = false,
  teamWorkspaceTab = 'overview',
  onSelectTeamTab,
  onSelectPersonal,
  onSelectWorkspace,
  onOpenCreateWorkspace,
  onOpenJoinWorkspace,
  onRefreshWorkspaces,
}) => {
  const {tasks:agentTasks}=useAgentTasks();
  const activeTasks=agentTasks.filter(isAgentActive).length;
  const readyTasks=agentTasks.filter(task=>task.status==='review').length;
  const tasksLabel=`Agent tasks${activeTasks?`, ${activeTasks} working`:''}${readyTasks?`, ${readyTasks} ready for review`:''}`;
  const workflows = useWorkflowSettings();
  const [catalog, setCatalog] = useState<ProviderEntry[]>(providersProp || []);
  const [catalogLoaded, setCatalogLoaded] = useState(providersProp !== undefined);
  const [catalogError, setCatalogError] = useState<unknown>(null);

  useEffect(() => {
    if (providersProp !== undefined) {
      setCatalog(providersProp);
      setCatalogLoaded(true);
      return;
    }
    let active = true;
    const fetchCatalog = () => {
      getProviderCatalog()
        .then((data) => {
          if (active) {
            setCatalog(data);
            setCatalogLoaded(true);
            setCatalogError(null);
          }
        })
        .catch((err) => {
          if (active) {
            setCatalogError(err);
            setCatalogLoaded(true);
          }
        });
    };
    fetchCatalog();
    window.addEventListener('sthira:catalog-changed', fetchCatalog);
    return () => {
      active = false;
      window.removeEventListener('sthira:catalog-changed', fetchCatalog);
    };
  }, [providersProp]);

  const isConfigLoading = workflows.loading || !catalogLoaded;
  const configError = workflows.error || catalogError;
  const researchReady = isWorkflowReady(
    workflows.settings.research,
    catalog,
    isConfigLoading,
    configError
  );
  const planReady = isWorkflowReady(
    workflows.settings.plan,
    catalog,
    isConfigLoading,
    configError
  );
  const explorePlanAvailable = researchReady || planReady;

  const handleExplorePlanClick = () => {
    if (!explorePlanAvailable) return;
    const targetTab: ExplorePlanTab = researchReady ? 'research' : 'plan';
    if (onNavigateExplorePlan) {
      onNavigateExplorePlan(targetTab);
    } else {
      onNavigateScheduledTopics?.();
    }
  };

  const [isWorkflowInfoPinned, setIsWorkflowInfoPinned] = useState(false);
  const [isWorkflowInfoHovered, setIsWorkflowInfoHovered] = useState(false);
  const showWorkflowInfoPopover = isWorkflowInfoPinned || isWorkflowInfoHovered;
  const workflowInfoRef = useRef<HTMLDivElement>(null);
  const collapsedWorkflowInfoRef = useRef<HTMLDivElement>(null);

  const closeWorkflowInfoPopover = () => {
    setIsWorkflowInfoPinned(false);
    setIsWorkflowInfoHovered(false);
  };

  useEffect(() => {
    if (!showWorkflowInfoPopover) return;
    const handleClickOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        (workflowInfoRef.current && workflowInfoRef.current.contains(target)) ||
        (collapsedWorkflowInfoRef.current && collapsedWorkflowInfoRef.current.contains(target))
      ) {
        return;
      }
      closeWorkflowInfoPopover();
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        closeWorkflowInfoPopover();
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    document.addEventListener('keydown', handleKeyDown);
    return () => {
      document.removeEventListener('mousedown', handleClickOutside);
      document.removeEventListener('keydown', handleKeyDown);
    };
  }, [showWorkflowInfoPopover]);
  const [tree, setTree] = useState<WorkspaceTree>({
    projects: [],
    unassociated_pages: [],
  });
  const [sidebarItems, setSidebarItems] = useState<SidebarItemsResponse>({
    projects: [],
    notes: [],
    objects: [],
  });
  const [objectTypes, setObjectTypes] = useState<ObjectType[]>([]);
  const [objectCounts, setObjectCounts] = useState<Record<string, number>>({});
  const [expandedProjects, setExpandedProjects] = useState<Record<string, boolean>>({});
  const [projectToDelete, setProjectToDelete] = useState<string | null>(null);

  // Settings Menu, Pinning, Renaming, Add to Project states
  const [pinnedIds, setPinnedIds] = useState<Record<string, boolean>>(() => {
    try {
      return JSON.parse(localStorage.getItem('sthira_pinned_items') || '{}');
    } catch {
      return {};
    }
  });
  const [openMenuId, setOpenMenuId] = useState<string | null>(null);
  const [recentCreatedId, markCreated] = useCreatedHighlight();
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renamingText, setRenamingText] = useState('');
  const [addToProjectTarget, setAddToProjectTarget] = useState<{ id: string; title: string } | null>(null);

  const [isCreatingProject, setIsCreatingProject] = useState(false);
  const [newProjectName, setNewProjectName] = useState('');
  const [newProjectPurpose, setNewProjectPurpose] = useState('');
  const [isSubmittingProject, setIsSubmittingProject] = useState(false);

  // Resizable sidebar width with localStorage persistence
  const [sidebarWidth, setSidebarWidth] = useState<number>(() => {
    try {
      const saved = localStorage.getItem('sthira_sidebar_width');
      if (saved) {
        const parsed = parseInt(saved, 10);
        if (!isNaN(parsed) && parsed >= 200 && parsed <= 700) {
          return parsed;
        }
      }
    } catch {}
    return 264;
  });
  const [isDragging, setIsDragging] = useState(false);

  const handleMouseDown = (e: React.MouseEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleResetWidth = () => {
    setSidebarWidth(264);
    try {
      localStorage.setItem('sthira_sidebar_width', '264');
    } catch {}
  };

  useEffect(() => {
    if (!isDragging) return;

    const handleMouseMove = (e: MouseEvent) => {
      // Dynamic max width: min 200px, max 45% of viewport width (up to 700px)
      const maxW = Math.max(400, Math.min(700, window.innerWidth * 0.45));
      const newWidth = Math.min(Math.max(e.clientX, 200), maxW);
      setSidebarWidth(newWidth);
    };

    const handleMouseUp = () => {
      setIsDragging(false);
    };

    document.addEventListener('mousemove', handleMouseMove);
    document.addEventListener('mouseup', handleMouseUp);
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';

    return () => {
      document.removeEventListener('mousemove', handleMouseMove);
      document.removeEventListener('mouseup', handleMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isDragging]);

  useEffect(() => {
    if (!isDragging) {
      try {
        localStorage.setItem('sthira_sidebar_width', sidebarWidth.toString());
      } catch {}
    }
  }, [sidebarWidth, isDragging]);

  // Close menus on outside click
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      const target = e.target as HTMLElement;
      if (!target.closest('[data-menu-container]')) {
        setOpenMenuId(null);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  // Real-time optimistic title update from active FocusView typing
  useEffect(() => {
    if (realtimeTitleUpdate && realtimeTitleUpdate.id) {
      setTree((prev) => ({
        projects: prev.projects.map((proj) => ({
          ...proj,
          pages: proj.pages.map((p) =>
            p.id === realtimeTitleUpdate.id
              ? { ...p, title: realtimeTitleUpdate.title }
              : p
          ),
        })),
        unassociated_pages: prev.unassociated_pages.map((p) =>
          p.id === realtimeTitleUpdate.id
            ? { ...p, title: realtimeTitleUpdate.title }
            : p
        ),
      }));
    }
  }, [realtimeTitleUpdate]);

  const handleTogglePin = async (id: string, itemType: string, currentPinned: boolean, e?: React.MouseEvent) => {
    if (e) e.stopPropagation();
    try {
      await togglePin(id, itemType, !currentPinned);
      setPinnedIds((prev) => {
        const next = { ...prev, [id]: !currentPinned };
        try {
          localStorage.setItem('sthira_pinned_items', JSON.stringify(next));
        } catch {}
        return next;
      });
      await loadTree();
    } catch (err) {
      console.error('Failed to toggle pin', err);
    }
    setOpenMenuId(null);
  };

  const startInlineRename = (id: string, currentText: string, _kind: 'project' | 'artifact', e?: React.MouseEvent) => {
    if (e) e.stopPropagation();
    setRenamingId(id);
    setRenamingText(currentText);
    setOpenMenuId(null);
  };

  const commitRename = async (id: string, kind: 'project' | 'artifact') => {
    if (!renamingText.trim()) {
      setRenamingId(null);
      return;
    }
    try {
      if (kind === 'project') {
        await renameProject(id, renamingText.trim());
      } else {
        await renameArtifact(id, renamingText.trim());
        if (onArtifactRenamed) {
          onArtifactRenamed(id, renamingText.trim());
        }
      }
      await loadTree();
    } catch (err) {
      console.error('Rename failed', err);
    } finally {
      setRenamingId(null);
    }
  };

  const handleDuplicateProjectAction = async (projId: string, e?: React.MouseEvent) => {
    if (e) e.stopPropagation();
    setOpenMenuId(null);
    try {
      const copy = await duplicateProject(projId);
      emitItemCreated(copy.id);
      markCreated(copy.id);
      await loadTree();
      setExpandedProjects((prev) => ({ ...prev, [copy.id]: true }));
      onOpenProject(copy.id);
    } catch (err) {
      console.error('Failed to duplicate project', err);
    }
  };

  const handleCreateProjectSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjectName.trim() || isSubmittingProject) return;
    try {
      setIsSubmittingProject(true);
      const proj = await createProject(newProjectName.trim(), newProjectPurpose.trim() || undefined);
      emitItemCreated(proj.id);
      markCreated(proj.id);
      setExpandedProjects((prev) => ({ ...prev, [proj.id]: true }));
      setIsCreatingProject(false);
      setNewProjectName('');
      setNewProjectPurpose('');
      await loadTree();
      onOpenProject(proj.id);
    } catch (err) {
      console.error('Failed to create project', err);
    } finally {
      setIsSubmittingProject(false);
    }
  };

  const loadTree = async () => {
    try {
      const [data, types, counts, sidebarData] = await Promise.all([
        getWorkspaceTree().catch(() => ({ projects: [], unassociated_pages: [] })),
        listObjectTypes().catch(() => []),
        getObjectTypeCounts().catch(() => ({})),
        getSidebarItems().catch(() => ({ projects: [], notes: [], objects: [] })),
      ]);
      setTree(data || { projects: [], unassociated_pages: [] });
      setObjectTypes(types || []);
      setObjectCounts(counts || {});
      setSidebarItems(sidebarData || { projects: [], notes: [], objects: [] });

      // Auto-expand active project if present
      if (activeProjectId) {
        setExpandedProjects((prev) => ({
          ...prev,
          [activeProjectId]: true,
        }));
      }
    } catch (err) {
      console.error('Failed to load workspace tree', err);
    }
  };

  useEffect(() => {
    loadTree();
  }, [refreshTrigger, activeProjectId]);

  useEffect(() => {
    const handleRefresh = () => {
      loadTree();
    };
    window.addEventListener('sthira:refresh_objects', handleRefresh);
    return () => window.removeEventListener('sthira:refresh_objects', handleRefresh);
  }, []);

  const toggleProjectExpand = (projectId: string, e: React.MouseEvent) => {
    e.stopPropagation();
    setExpandedProjects((prev) => ({
      ...prev,
      [projectId]: !prev[projectId],
    }));
  };

  const handleCreatePageInProject = async (projectId: string, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      const art = await createPage(projectId, 'Untitled Page');
      emitItemCreated(art.id);
      markCreated(art.id);
      // Ensure project is expanded
      setExpandedProjects((prev) => ({ ...prev, [projectId]: true }));
      await loadTree();
      onOpenArtifact(art.id, projectId);
    } catch (err) {
      console.error('Failed to create page in project', err);
    }
  };

  const handleCreateLooseNote = async (e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      const art = await createPage(null, 'Untitled Note');
      emitItemCreated(art.id);
      markCreated(art.id);
      await loadTree();
      onOpenArtifact(art.id, null);
    } catch (err) {
      console.error('Failed to create loose note', err);
    }
  };

  const navigationRowProps = {
    role: 'button',
    tabIndex: 0,
    onKeyDown: (event: React.KeyboardEvent<HTMLDivElement>) => {
      if (event.target === event.currentTarget && (event.key === 'Enter' || event.key === ' ')) {
        event.preventDefault();
        event.currentTarget.click();
      }
    },
  };

  if (isCollapsed) {
    return (
      <aside className="sthira-sidebar sidebar-collapsed w-14 bg-sthira-app border-r border-sthira-border flex flex-col items-center py-3.5 h-screen shrink-0 transition-[width] duration-150 ease-out select-none z-30 justify-between">
        <div className="flex flex-col items-center gap-3">
          {/* Logo / Home */}
          <button
            type="button"
            data-guide-target="home"
            onClick={onNavigateHome}
            title="Sthira Home"
            aria-current={currentView === 'home' ? 'page' : undefined}
            className="w-9 h-9 rounded-xl bg-sthira-primary border border-transparent flex items-center justify-center text-sthira-on-primary shadow-sm hover:opacity-90 transition-opacity cursor-pointer"
          >
            <Sprout size={20} strokeWidth={1.7} />
          </button>

          <button
            type="button"
            onClick={onToggleCollapse}
            title="Expand Sidebar"
            className="w-8 h-8 rounded-lg bg-sthira-surface-muted hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text flex items-center justify-center transition-colors cursor-pointer"
          >
            <PanelLeft className="w-4 h-4" />
          </button>

          <div className="w-6 h-px bg-sthira-border my-1" />

          {/* Search Trigger */}
          <button
            type="button"
            data-guide-target="search"
            onClick={onOpenSearch}
            title="Search workspace"
            className="w-8 h-8 rounded-lg text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted flex items-center justify-center transition-colors cursor-pointer"
          >
            <Search className="w-4 h-4" />
          </button>

          {/* 2. All Files Trigger */}
          <button
            type="button"
            data-guide-target="files"
            data-testid="nav-workspace-index-collapsed"
            aria-current={currentView === 'workspace_index' ? 'page' : undefined}
            onClick={() => onNavigateWorkspaceIndex?.('all')}
            title="All Files"
            className={`w-8 h-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer ${
              currentView === 'workspace_index'
                ? 'bg-sthira-primary text-sthira-on-primary font-semibold'
                : 'text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted'
            }`}
          >
            <Folder className="w-4 h-4" />
          </button>

{!isPublicBeta() && <>
          {/* 3. Explore & Plan Trigger */}
          {explorePlanAvailable ? (
            <button
              type="button"
              data-guide-target="research"
              data-testid="nav-explore-plan-collapsed"
              aria-current={currentView === 'explore_plan' || currentView === 'scheduled_topics' ? 'page' : undefined}
              onClick={handleExplorePlanClick}
              title="🧭 Explore & Plan"
              className={`w-8 h-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer ${
                currentView === 'explore_plan' || currentView === 'scheduled_topics'
                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold'
                  : 'text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted'
              }`}
            >
              <Compass className="w-4 h-4" />
            </button>
          ) : (
            <div
              ref={collapsedWorkflowInfoRef}
              className="relative flex items-center justify-center"
              data-testid="sidebar-explore-plan-collapsed-disabled-container"
              onMouseLeave={() => setIsWorkflowInfoHovered(false)}
            >
              <button
                type="button"
                data-guide-target="research"
                data-testid="nav-explore-plan-collapsed"
                disabled
                aria-disabled="true"
                tabIndex={-1}
                title="Enable this workflow and select a model in Settings."
                className="w-8 h-8 rounded-lg flex items-center justify-center opacity-50 cursor-not-allowed text-sthira-text-muted select-none"
              >
                <Compass className="w-4 h-4" />
              </button>
              <button
                type="button"
                data-testid="sidebar-setup-ai-collapsed-btn"
                onClick={(e) => {
                  e.stopPropagation();
                  setIsWorkflowInfoPinned((v) => !v);
                }}
                onMouseEnter={() => setIsWorkflowInfoHovered(true)}
                title="Workflow info: Click or hover to view details"
                aria-label="Workflow info: Enable this workflow and select a model in Settings."
                aria-expanded={showWorkflowInfoPopover}
                className="absolute -top-1 -right-1 w-4 h-4 rounded-full bg-sthira-surface border border-sthira-border flex items-center justify-center text-sthira-text-subtle hover:text-sthira-primary hover:border-sthira-primary transition-colors cursor-pointer shadow-xs"
              >
                <Info className="w-2.5 h-2.5" />
              </button>

              {/* Collapsed Information Popover */}
              {showWorkflowInfoPopover && (
                <div
                  data-testid="sidebar-workflow-info-popover-collapsed"
                  className="sthira-popover sthira-motion-popover absolute left-full ml-3 top-0 z-50 w-64 p-3.5 bg-sthira-surface border border-sthira-border rounded-xl shadow-xl text-xs font-sans text-left"
                >
                  <div className="flex items-start justify-between gap-2 mb-1.5">
                    <h4 className="font-semibold text-sthira-text flex items-center gap-1.5 text-xs">
                      <Compass className="w-3.5 h-3.5 text-sthira-primary shrink-0" />
                      <span>Explore &amp; Plan unavailable</span>
                    </h4>
                    <button
                      type="button"
                      onClick={closeWorkflowInfoPopover}
                      aria-label="Close info"
                      className="text-sthira-text-muted hover:text-sthira-text p-0.5 rounded cursor-pointer"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </div>
                  <p className="text-[11px] text-sthira-text-muted leading-relaxed mb-3">
                    This workflow is currently disabled. To use Research and Plan, enable the workflow in Settings and connect an active AI model.
                  </p>
                  <button
                    type="button"
                    data-testid="sidebar-open-settings-popover-collapsed-btn"
                    onClick={() => {
                      closeWorkflowInfoPopover();
                      openWorkflowSettings();
                    }}
                    className="w-full flex items-center justify-center gap-1.5 py-1.5 px-3 rounded-lg bg-sthira-primary text-sthira-on-primary font-semibold text-xs hover:opacity-90 transition-opacity cursor-pointer shadow-xs"
                  >
                    <span>Open Settings</span>
                    <ArrowUpRight className="w-3 h-3" />
                  </button>
                </div>
              )}
            </div>
          )}

          <button type="button" title="Agent" aria-label="Agent" aria-current={currentView === 'agent' ? 'page' : undefined} data-guide-target="agent" onClick={onNavigateAgent} className={`w-8 h-8 rounded-lg flex items-center justify-center ${currentView === 'agent' ? 'bg-sthira-primary text-sthira-on-primary' : 'text-sthira-text-muted hover:bg-sthira-surface-muted'}`}><Compass className="w-4 h-4" /></button>
          <button type="button" title={tasksLabel} aria-label={tasksLabel} data-guide-target="tasks" onClick={openAgentTasks} className="relative w-8 h-8 rounded-lg flex items-center justify-center text-sthira-text-muted hover:bg-sthira-surface-muted"><ListTodo className="w-4 h-4"/>{activeTasks > 0 ? <span className="sthira-agent-active-dot" aria-hidden="true" /> : readyTasks > 0 ? <span className="sthira-agent-ready-dot" aria-hidden="true" /> : null}{activeTasks+readyTasks>0&&<small>{activeTasks+readyTasks}</small>}</button>
          <button type="button" title="Memory" aria-label="Memory" aria-current={currentView === 'memory' ? 'page' : undefined} data-guide-target="memory" onClick={onNavigateMemory} className={`w-8 h-8 rounded-lg flex items-center justify-center ${currentView === 'memory' ? 'bg-sthira-primary text-sthira-on-primary' : 'text-sthira-text-muted hover:bg-sthira-surface-muted'}`}><BookOpen className="w-4 h-4" /></button>
          {/* 4. Graph Trigger */}
          <button
            type="button"
            data-guide-target="graph"
            data-testid="nav-knowledge-graph-collapsed"
            aria-current={currentView === 'graph' ? 'page' : undefined}
            onClick={onNavigateGraph}
            title="Knowledge Graph"
            className={`w-8 h-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer ${
              currentView === 'graph'
                ? 'bg-sthira-primary text-sthira-on-primary font-semibold'
                : 'text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted'
            }`}
          >
            <Share2 className="w-4 h-4" />
          </button>

          {/* 5. Canvas Trigger */}
          {spatialCanvasEnabled() && (<button
            type="button"
            data-guide-target="canvas"
            data-testid="nav-canvas-collapsed"
            aria-current={currentView === 'canvas' ? 'page' : undefined}
            onClick={() => onOpenCanvas()}
            title="Spatial canvas"
            className={`sidebar-canvas-button w-8 h-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer ${
              currentView === 'canvas'
                ? 'bg-sthira-primary text-sthira-on-primary font-semibold'
                : 'text-sthira-text-muted hover:bg-sthira-surface-muted'
            }`}
          >
            <LayoutGrid className="w-4 h-4" />
          </button>)}
          <span
            data-testid="nav-scheduled-feeds-collapsed"
            className="hidden"
            onClick={() => (onNavigateScheduledTopics ? onNavigateScheduledTopics() : onNavigateExplorePlan?.())}
          />

</>}
        </div>

        {/* Bottom controls */}
        <div className="flex flex-col items-center gap-2">
          <ThemeToggle />
          {onOpenTour && <button type="button" className="context-info-button sidebar-help-button" aria-label="Show page tour" title="Show page tour" onClick={onOpenTour}>
            <Compass size={16} aria-hidden="true" />
          </button>}
          {onOpenHelp && <button type="button" className="context-info-button sidebar-help-button" aria-label="Help" title="Workspace help" onClick={onOpenHelp}>
            <CircleHelp size={16} aria-hidden="true" />
          </button>}
          <button
            type="button"
            data-guide-target="settings"
            onClick={onOpenSettings}
            title="Model Settings"
            className="w-8 h-8 rounded-lg text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted flex items-center justify-center transition-colors cursor-pointer"
          >
            <SlidersHorizontal className="w-4 h-4" />
          </button>
{!isPublicBeta() &&           <button
            type="button"
            data-beta-account="deferred"
            onClick={onOpenAccount}
            title="Account"
            className="w-8 h-8 rounded-full bg-sthira-surface-muted hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text flex items-center justify-center transition-colors border border-sthira-border cursor-pointer"
          >
            <User className="w-3.5 h-3.5" />
          </button>}
        </div>
      </aside>
    );
  }

  return (
    <aside
      style={{ '--sidebar-user-width': `${sidebarWidth}px` } as React.CSSProperties}
      className={`sthira-sidebar relative bg-sthira-app border-r border-sthira-border flex flex-col h-screen shrink-0 select-none z-30 ${
        isDragging ? '' : 'transition-[width] duration-150 ease-out'
      }`}
    >
      {/* Top Header */}
      <div className="sidebar-brand">
        <button
          type="button"
          data-guide-target="home"
          onClick={activeWorkspace && onSelectPersonal ? onSelectPersonal : onNavigateHome}
          className="flex items-center gap-2.5 hover:opacity-85 transition-opacity cursor-pointer group"
        >
          <div className="w-8 h-8 rounded-xl bg-sthira-primary flex items-center justify-center text-sthira-on-primary shadow-xs">
            <Sprout size={20} strokeWidth={1.7} />
          </div>
          <span className="text-[23px] font-semibold font-editorial tracking-tight text-sthira-text">
            Sthira
          </span>
        </button>

        <div className="flex items-center gap-1">
          <ThemeToggle />
          <button
            type="button"
            onClick={onToggleCollapse}
            title="Collapse Sidebar"
            className="p-1.5 rounded-lg text-sthira-text-muted hover:bg-sthira-surface-muted hover:text-sthira-text transition-colors cursor-pointer"
          >
            <PanelLeftClose className="w-4 h-4" />
          </button>
        </div>
      </div>

      {!isPublicBeta() && onOpenCreateWorkspace && onOpenJoinWorkspace && onSelectPersonal && onSelectWorkspace && (
        <WorkspaceSwitcher
          activeWorkspace={activeWorkspace}
          workspaces={workspaces}
          incomingTransfers={incomingTransfers}
          session={googleSession}
          loading={workspacesLoading}
          onSelectPersonal={onSelectPersonal}
          onSelectWorkspace={onSelectWorkspace}
          onOpenCreate={onOpenCreateWorkspace}
          onOpenJoin={onOpenJoinWorkspace}
          onOpenAccount={onOpenAccount}
          onRefreshWorkspaces={onRefreshWorkspaces}
        />
      )}

      {activeWorkspace ? (
        <>
          <div className="sidebar-navigation space-y-1">
            <button
              type="button"
              onClick={() => onSelectTeamTab?.('overview')}
              aria-current={teamWorkspaceTab === 'overview' ? 'page' : undefined}
              className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
                teamWorkspaceTab === 'overview'
                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
                  : 'text-sthira-text hover:bg-sthira-surface-muted'
              }`}
            >
              <Home className="w-4 h-4" />
              <span>Workspace overview</span>
            </button>
            <button
              type="button"
              onClick={() => onSelectTeamTab?.('projects')}
              aria-current={teamWorkspaceTab === 'projects' ? 'page' : undefined}
              className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
                teamWorkspaceTab === 'projects'
                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
                  : 'text-sthira-text hover:bg-sthira-surface-muted'
              }`}
            >
              <FolderOpen className="w-4 h-4" />
              <span>Projects</span>
            </button>
            <button
              type="button"
              onClick={() => onSelectTeamTab?.('pages')}
              aria-current={teamWorkspaceTab === 'pages' ? 'page' : undefined}
              className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
                teamWorkspaceTab === 'pages'
                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
                  : 'text-sthira-text hover:bg-sthira-surface-muted'
              }`}
            >
              <FileText className="w-4 h-4" />
              <span>Pages</span>
            </button>
            <button
              type="button"
              onClick={() => onSelectTeamTab?.('activity')}
              aria-current={teamWorkspaceTab === 'activity' ? 'page' : undefined}
              className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
                teamWorkspaceTab === 'activity'
                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
                  : 'text-sthira-text hover:bg-sthira-surface-muted'
              }`}
            >
              <Activity className="w-4 h-4" />
              <span>Activity</span>
            </button>
            <button
              type="button"
              onClick={() => onSelectTeamTab?.('members')}
              aria-current={teamWorkspaceTab === 'members' ? 'page' : undefined}
              className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
                teamWorkspaceTab === 'members'
                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
                  : 'text-sthira-text hover:bg-sthira-surface-muted'
              }`}
            >
              <Users className="w-4 h-4" />
              <span>Workspace settings · Members</span>
            </button>
            <button
              type="button"
              onClick={() => onSelectPersonal?.()}
              className="sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs text-sthira-text hover:bg-sthira-surface-muted transition-colors cursor-pointer"
            >
              <HardDrive className="w-4 h-4" />
              <span>Personal workspace</span>
            </button>
          </div>
          <div className="sidebar-tree flex-1 px-4 py-3 text-[11px] text-sthira-text-muted">
            Team pages, discussions, and reviewed changes are stored separately from your Personal vault.
          </div>
        </>
      ) : (
        <>
      {/* Quick Search & Main Navigation */}
      <div className="sidebar-navigation">
        <button
          type="button"
          data-guide-target="search"
          onClick={onOpenSearch}
          className="sidebar-search w-full flex items-center justify-between px-3 py-2 rounded-xl bg-sthira-surface hover:bg-sthira-canvas text-xs text-sthira-text-muted hover:text-sthira-text transition-colors cursor-pointer border border-sthira-border shadow-2xs mb-2"
        >
          <span className="flex items-center gap-2">
            <Search className="w-3.5 h-3.5 text-sthira-text-muted" />
            <span>Search workspace...</span>
          </span>
          <kbd className="text-[10px] bg-sthira-surface-muted px-1.5 py-0.5 rounded text-sthira-text font-mono border border-sthira-border">
            {typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘K' : 'Ctrl K'}
          </kbd>
        </button>

        {/* 1. Home */}
        <button
          type="button"
          data-testid="nav-home"
          data-guide-target="home"
          onClick={onNavigateHome}
          aria-current={currentView === 'home' ? 'page' : undefined}
          className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
            currentView === 'home'
              ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
              : 'text-sthira-text hover:bg-sthira-surface-muted'
          }`}
        >
          <Home className="w-4 h-4" />
          <span>Home</span>
        </button>

        {/* 2. All Files */}
        <button
          type="button"
          data-guide-target="files"
          data-testid="nav-workspace-index"
          aria-current={currentView === 'workspace_index' ? 'page' : undefined}
          onClick={() => onNavigateWorkspaceIndex?.('all')}
          title="All Files — every project, note, and typed object"
          className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
            currentView === 'workspace_index'
              ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
              : 'text-sthira-text hover:bg-sthira-surface-muted'
          }`}
        >
          <Folder className="w-4 h-4" />
          <span>All Files</span>
        </button>

{!isPublicBeta() && <>
        {/* 3. Explore & Plan */}
        {explorePlanAvailable ? (
          <button
            type="button"
            data-guide-target="research"
            data-testid="nav-explore-plan"
            aria-current={currentView === 'explore_plan' || currentView === 'scheduled_topics' ? 'page' : undefined}
            onClick={handleExplorePlanClick}
            title="🧭 Explore & Plan — unified research, planning, trackers, and digests"
            className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
              currentView === 'explore_plan' || currentView === 'scheduled_topics'
                ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
                : 'text-sthira-text hover:bg-sthira-surface-muted'
            }`}
          >
            <Compass className="w-4 h-4" />
            <span>Explore &amp; Plan</span>
          </button>
        ) : (
          <div
            ref={workflowInfoRef}
            data-testid="sidebar-explore-plan-disabled-container"
            className="relative w-full"
            onMouseLeave={() => setIsWorkflowInfoHovered(false)}
          >
            <div
              className="sidebar-nav-row w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs text-sthira-text-muted select-none group"
            >
              <button
                type="button"
                data-guide-target="research"
                data-testid="nav-explore-plan"
                disabled
                aria-disabled="true"
                tabIndex={-1}
                aria-describedby="sidebar-explore-plan-disabled-hint"
                title="Enable this workflow and select a model in Settings."
                className="flex items-center gap-2.5 cursor-not-allowed text-sthira-text-muted opacity-50 select-none flex-1 text-left bg-transparent border-0 p-0"
              >
                <Compass className="w-4 h-4 shrink-0" />
                <span>Explore &amp; Plan</span>
              </button>
              <span id="sidebar-explore-plan-disabled-hint" className="sr-only">
                Enable this workflow and select a model in Settings.
              </span>
              <button
                type="button"
                data-testid="sidebar-setup-ai-btn"
                onClick={(e) => {
                  e.stopPropagation();
                  setIsWorkflowInfoPinned((v) => !v);
                }}
                onMouseEnter={() => setIsWorkflowInfoHovered(true)}
                title="Workflow info: Click or hover to view details"
                aria-label="Workflow info: Enable this workflow and select a model in Settings."
                aria-expanded={showWorkflowInfoPopover}
                className="p-1 -mr-1 rounded-md text-sthira-text-subtle hover:text-sthira-primary hover:bg-sthira-surface-muted transition-colors cursor-pointer shrink-0"
              >
                <Info className="w-3.5 h-3.5" />
              </button>
            </div>

            {/* Information Popover */}
            {showWorkflowInfoPopover && (
              <div
                data-testid="sidebar-workflow-info-popover"
                className="sthira-popover sthira-motion-popover absolute left-2 right-2 top-full mt-1 z-50 p-3.5 bg-sthira-surface border border-sthira-border rounded-xl shadow-xl text-xs font-sans"
              >
                <div className="flex items-start justify-between gap-2 mb-1.5">
                  <h4 className="font-semibold text-sthira-text flex items-center gap-1.5 text-xs">
                    <Compass className="w-3.5 h-3.5 text-sthira-primary shrink-0" />
                    <span>Explore &amp; Plan unavailable</span>
                  </h4>
                  <button
                    type="button"
                    onClick={closeWorkflowInfoPopover}
                    aria-label="Close info"
                    className="text-sthira-text-muted hover:text-sthira-text p-0.5 rounded cursor-pointer"
                  >
                    <X className="w-3 h-3" />
                  </button>
                </div>
                <p className="text-[11px] text-sthira-text-muted leading-relaxed mb-3">
                  This workflow is currently disabled. To use Research and Plan, enable the workflow in Settings and connect an active AI model.
                </p>
                <button
                  type="button"
                  data-testid="sidebar-open-settings-popover-btn"
                  onClick={() => {
                    closeWorkflowInfoPopover();
                    openWorkflowSettings();
                  }}
                  className="w-full flex items-center justify-center gap-1.5 py-1.5 px-3 rounded-lg bg-sthira-primary text-sthira-on-primary font-semibold text-xs hover:opacity-90 transition-opacity cursor-pointer shadow-xs"
                >
                  <span>Open Settings</span>
                  <ArrowUpRight className="w-3 h-3" />
                </button>
              </div>
            )}
          </div>
        )}

        <div className="sidebar-agent-controls"><button type="button" data-testid="nav-agent" aria-current={currentView === 'agent' ? 'page' : undefined} data-guide-target="agent" onClick={onNavigateAgent} className={`sidebar-nav-row flex-1 flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${currentView === 'agent' ? 'bg-sthira-primary text-sthira-on-primary font-semibold' : 'text-sthira-text hover:bg-sthira-surface-muted'}`}><Compass className="w-4 h-4"/><span>Agent</span></button><button type="button" className="sidebar-agent-tasks" aria-label={tasksLabel} title={tasksLabel} data-guide-target="tasks" onClick={openAgentTasks}><ListTodo size={16}/>{activeTasks > 0 ? <span className="sthira-agent-active-dot" aria-hidden="true" /> : readyTasks > 0 ? <span className="sthira-agent-ready-dot" aria-hidden="true" /> : null}{activeTasks+readyTasks>0&&<span>{activeTasks+readyTasks}</span>}</button></div>
        <button type="button" data-testid="nav-memory" aria-current={currentView === 'memory' ? 'page' : undefined} data-guide-target="memory" onClick={onNavigateMemory} className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${currentView === 'memory' ? 'bg-sthira-primary text-sthira-on-primary font-semibold' : 'text-sthira-text hover:bg-sthira-surface-muted'}`}><BookOpen className="w-4 h-4"/><span>Memory</span></button>
        {/* 4. Knowledge Graph */}
        <button
          type="button"
          data-guide-target="graph"
          data-testid="nav-knowledge-graph"
          aria-current={currentView === 'graph' ? 'page' : undefined}
          onClick={onNavigateGraph}
          className={`sidebar-nav-row w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
            currentView === 'graph'
              ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
              : 'text-sthira-text hover:bg-sthira-surface-muted'
          }`}
        >
          <Share2 className="w-4 h-4" />
          <span>Knowledge Graph</span>
        </button>

        {/* 5. Canvas */}
        {spatialCanvasEnabled() && (<button
          type="button"
          data-guide-target="canvas"
          data-testid="nav-canvas"
          aria-current={currentView === 'canvas' ? 'page' : undefined}
          onClick={() => onOpenCanvas()}
          className={`sidebar-nav-row sidebar-canvas-button w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs transition-colors cursor-pointer ${
            currentView === 'canvas'
              ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs'
              : 'text-sthira-text hover:bg-sthira-surface-muted'
          }`}
        >
          <LayoutGrid className="w-4 h-4" />
          <span>Spatial canvas</span>
        </button>)}
        {/* Backward-compatibility alias for tests referencing nav-scheduled-feeds */}
        <span
          data-testid="nav-scheduled-feeds"
          className="hidden"
          onClick={() => (onNavigateScheduledTopics ? onNavigateScheduledTopics() : onNavigateExplorePlan?.())}
        />
        {/* Granular workflow navigation aliases for testing and accessibility */}
        <button
          type="button"
          data-testid="nav-research"
          className="sr-only"
          disabled={!researchReady}
          aria-disabled={!researchReady ? 'true' : undefined}
          title={!researchReady ? 'Enable this workflow and select a model in Settings.' : undefined}
          onClick={() => {
            if (researchReady) onNavigateExplorePlan ? onNavigateExplorePlan('research') : onNavigateScheduledTopics?.();
          }}
        >
          Research
        </button>
        <button
          type="button"
          data-testid="nav-plan"
          className="sr-only"
          disabled={!planReady}
          aria-disabled={!planReady ? 'true' : undefined}
          title={!planReady ? 'Enable this workflow and select a model in Settings.' : undefined}
          onClick={() => {
            if (planReady) onNavigateExplorePlan ? onNavigateExplorePlan('plan') : onNavigateScheduledTopics?.();
          }}
        >
          Plan
        </button>

</>}
      </div>

      {/* Tree Navigation Scroll Container */}
      <div className="sidebar-tree">
        {/* 1. PROJECTS SECTION */}
        <div>
          <div className="sidebar-group-heading">
            <span className="text-[11px] font-bold text-sthira-text-subtle uppercase tracking-wider">
              Projects
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                data-testid="btn-view-all-projects"
                onClick={() => onNavigateWorkspaceIndex?.('projects')}
                className="text-[10px] text-sthira-text-muted hover:text-sthira-text hover:underline cursor-pointer font-medium"
              >
                View all
              </button>
              <button
                type="button"
                data-testid="btn-new-project"
                onClick={() => setIsCreatingProject(true)}
                title="New Project"
                className="p-0.5 rounded hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text transition-colors cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          {isCreatingProject && (
            <form
              onSubmit={handleCreateProjectSubmit}
              data-testid="form-new-project"
              className="p-3 mb-2 bg-sthira-surface rounded-xl border border-sthira-border shadow-xs space-y-2"
            >
              <input
                type="text"
                autoFocus
                required
                aria-label="Project name"
                data-testid="input-new-project-name"
                value={newProjectName}
                onChange={(e) => setNewProjectName(e.target.value)}
                placeholder="Project Name..."
                className="w-full min-h-[40px] px-3 py-2 text-sm font-medium rounded-lg border border-sthira-border bg-sthira-canvas text-sthira-text placeholder:text-sthira-text-subtle outline-none focus:border-sthira-primary"
              />
              <input
                type="text"
                aria-label="Project purpose"
                data-testid="input-new-project-purpose"
                value={newProjectPurpose}
                onChange={(e) => setNewProjectPurpose(e.target.value)}
                placeholder="Purpose (optional)..."
                className="w-full min-h-[40px] px-3 py-2 text-sm rounded-lg border border-sthira-border bg-sthira-canvas text-sthira-text placeholder:text-sthira-text-subtle outline-none focus:border-sthira-primary"
              />
              <div className="flex items-center justify-end gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => setIsCreatingProject(false)}
                  className="sthira-button-secondary"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={isSubmittingProject || !newProjectName.trim()}
                  data-testid="btn-submit-new-project"
                  className="sthira-button-primary"
                >
                  {isSubmittingProject ? 'Creating...' : 'Create'}
                </button>
              </div>
            </form>
          )}

          {((sidebarItems?.projects?.length ?? 0) === 0 && (tree?.projects?.length ?? 0) === 0 && !isCreatingProject) ? (
            <div className="px-2 py-2 text-[11px] text-sthira-text-subtle italic">
              No projects yet
            </div>
          ) : (
            <div className="space-y-0.5">
              {(sidebarItems?.projects?.length ? sidebarItems.projects : (tree?.projects || []).slice(0, 7).map(p => ({
                id: p.id,
                title: p.name,
                item_type: 'project',
                is_pinned: !!pinnedIds[p.id],
                last_accessed_at: p.updated_at,
                updated_at: p.updated_at,
              }))).slice(0, 7).map((proj) => {
                const isExpanded = !!expandedProjects[proj.id];
                const isActiveProj =
                  (currentView === 'project' || currentView === 'focus') && activeProjectId === proj.id && !activeArtifactId;
                const isPinned = proj.is_pinned ?? !!pinnedIds[proj.id];
                const treeProj = (tree?.projects || []).find((p) => p.id === proj.id);

                return (
                  <div key={proj.id} className="rounded-lg sthira-motion-reveal" data-just-created={recentCreatedId === proj.id ? 'true' : undefined}>
                    {/* Project Header Row */}
                    <div
                      {...navigationRowProps}
                      aria-label={`Open project ${proj.title}`}
                      aria-current={isActiveProj ? 'page' : undefined}
                      onClick={() => onOpenProject(proj.id)}
                      className={`group flex items-center justify-between px-2 py-1.5 rounded-lg cursor-pointer transition-colors ${
                        isActiveProj
                          ? 'bg-sthira-surface-muted text-sthira-text font-semibold shadow-2xs border border-sthira-border-strong'
                          : 'text-sthira-text hover:bg-sthira-surface-muted/70 hover:text-sthira-text'
                      }`}
                    >
                      <div className="flex items-center gap-1.5 min-w-0 flex-1">
                        <button
                          type="button"
                          onClick={(e) => toggleProjectExpand(proj.id, e)}
                          aria-expanded={isExpanded}
                          aria-label={`${isExpanded ? 'Collapse' : 'Expand'} ${proj.title}`}
                          className="p-0.5 rounded hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text transition-colors"
                        >
                          <ChevronRight className="w-3.5 h-3.5 sthira-disclosure-chevron" data-expanded={isExpanded ? 'true' : 'false'} />
                        </button>
                        {isExpanded ? (
                          <FolderOpen className="w-3.5 h-3.5 text-amber-600 dark:text-amber-400 shrink-0" />
                        ) : (
                          <Folder className="w-3.5 h-3.5 text-amber-600 dark:text-amber-400 shrink-0" />
                        )}
                        {renamingId === proj.id ? (
                          <input
                            type="text"
                            autoFocus
                            data-testid={`input-rename-project-${proj.id}`}
                            value={renamingText}
                            onClick={(e) => e.stopPropagation()}
                            onChange={(e) => setRenamingText(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') commitRename(proj.id, 'project');
                              else if (e.key === 'Escape') setRenamingId(null);
                            }}
                            onBlur={() => commitRename(proj.id, 'project')}
                            className="px-1.5 py-0.5 text-xs rounded border border-sthira-primary bg-sthira-surface text-sthira-text outline-none w-32"
                          />
                        ) : (
                          <span className="truncate text-xs font-medium flex items-center gap-1">
                            <span>{proj.title}</span>
                            {isPinned && (
                              <span
                                data-testid={`pinned-chip-${proj.id}`}
                                className="text-[10px] shrink-0"
                                title="Pinned"
                              >
                                📌
                              </span>
                            )}
                          </span>
                        )}
                      </div>

                      {/* Reserve a stable menu target so hovering cannot shift the project name. */}
                      <div
                        className="flex items-center gap-1 shrink-0 relative"
                        data-project-actions
                        data-menu-container
                      >
                        <button
                          type="button"
                          data-testid={`btn-project-menu-${proj.id}`}
                          onClick={(e) => {
                            e.stopPropagation();
                            setOpenMenuId(openMenuId === `proj-${proj.id}` ? null : `proj-${proj.id}`);
                          }}
                          title="Project settings"
                          className="opacity-0 group-hover:opacity-100 p-0.5 rounded hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text cursor-pointer transition-opacity"
                        >
                          <MoreHorizontal className="w-3.5 h-3.5" />
                        </button>

                        {/* Project 3-Dots Popup Menu */}
                        {openMenuId === `proj-${proj.id}` && (
                          <div className="sthira-motion-popover absolute right-0 top-6 z-50 w-44 bg-sthira-surface border border-sthira-border rounded-xl shadow-xl py-1 text-xs">
                            <button
                              type="button"
                              data-testid={`btn-pin-project-${proj.id}`}
                              onClick={(e) => handleTogglePin(proj.id, 'project', isPinned, e)}
                              className="w-full flex items-center gap-2 px-3 py-1.5 hover:bg-sthira-canvas text-left text-sthira-text-muted hover:text-sthira-text cursor-pointer"
                            >
                              <Pin className="w-3.5 h-3.5 text-sthira-text-subtle" />
                              <span>{isPinned ? 'Unpin from Top' : 'Pin to Top'}</span>
                            </button>
                            <button type="button" onClick={(event) => { setOpenMenuId(null); void handleCreatePageInProject(proj.id, event); }} className="w-full flex items-center gap-2 px-3 py-1.5 hover:bg-sthira-canvas text-left text-sthira-text-muted">
                              <Plus className="w-3.5 h-3.5" /><span>New page</span>
                            </button>
                            <button
                              type="button"
                              data-testid={`btn-duplicate-project-${proj.id}`}
                              onClick={(e) => handleDuplicateProjectAction(proj.id, e)}
                              className="w-full flex items-center gap-2 px-3 py-1.5 hover:bg-sthira-canvas text-left text-sthira-text-muted hover:text-sthira-text cursor-pointer"
                            >
                              <Copy className="w-3.5 h-3.5 text-sthira-text-subtle" />
                              <span>Duplicate</span>
                            </button>
                            <button
                              type="button"
                              onClick={(e) => startInlineRename(proj.id, proj.title, 'project', e)}
                              className="w-full flex items-center gap-2 px-3 py-1.5 hover:bg-sthira-canvas text-left text-sthira-text-muted hover:text-sthira-text cursor-pointer"
                            >
                              <Edit3 className="w-3.5 h-3.5 text-sthira-text-subtle" />
                              <span>Rename</span>
                            </button>
                            <div className="h-px bg-sthira-border my-1" />
                            <button
                              type="button"
                              data-testid={`btn-delete-project-${proj.id}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                setOpenMenuId(null);
                                setProjectToDelete(proj.id);
                              }}
                              className="w-full flex items-center gap-2 px-3 py-1.5 hover:bg-red-50 dark:hover:bg-red-950/30 text-red-600 dark:text-red-400 text-left cursor-pointer"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                              <span>Delete Project</span>
                            </button>
                          </div>
                        )}
                      </div>
                    </div>

                    {/* Expanded Project Children: Canvases & Pages */}
                    {isExpanded && treeProj && (
                      <div className="ml-5 pl-1.5 border-l border-sthira-border py-0.5 space-y-0.5 sthira-tab-panel-settle">
                        {(spatialCanvasEnabled() ? treeProj.canvases : []).map((canvas) => {
                          const isActiveCanvas =
                            currentView === 'canvas' && activeCanvasId === canvas.id;
                          return (
                            <div
                              key={canvas.id}
                              onClick={() => onOpenCanvas(canvas.id, proj.id)}
                              className={`flex items-center gap-2 px-2 py-1 rounded-md cursor-pointer transition-colors ${
                                isActiveCanvas
                                  ? 'bg-sthira-primary text-sthira-on-primary font-medium shadow-xs border border-transparent dark:border-sthira-border-strong'
                                  : 'text-sthira-text-muted dark:text-sthira-text-muted hover:bg-sthira-surface-muted hover:text-sthira-text'
                              }`}
                            >
                              <LayoutGrid className="w-3 h-3 shrink-0" />
                              <span className="truncate text-[11px]">{canvas.name}</span>
                            </div>
                          );
                        })}

                        {treeProj.pages.map((page) => {
                          const isActivePage =
                            currentView === 'focus' && activeArtifactId === page.id;
                          const isPagePinned = !!pinnedIds[page.id];
                          return (
                            <div
                              key={page.id}
                              {...navigationRowProps}
                              data-just-created={recentCreatedId === page.id ? 'true' : undefined}
                      onClick={() => onOpenArtifact(page.id, proj.id)}
                              className={`sthira-motion-reveal group/page flex items-center justify-between px-2 py-1 rounded-md cursor-pointer transition-colors relative ${
                                isActivePage
                                  ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs border border-transparent dark:border-sthira-border-strong'
                                  : 'text-sthira-text-muted dark:text-sthira-text-muted hover:bg-sthira-surface-muted hover:text-sthira-text'
                              }`}
                            >
                              <div className="flex items-center gap-2 min-w-0 flex-1">
                                <FileText className="w-3 h-3 shrink-0" />
                                {renamingId === page.id ? (
                                  <input
                                    type="text"
                                    autoFocus
                                    data-testid={`input-rename-page-${page.id}`}
                                    value={renamingText}
                                    onClick={(e) => e.stopPropagation()}
                                    onChange={(e) => setRenamingText(e.target.value)}
                                    onKeyDown={(e) => {
                                      if (e.key === 'Enter') commitRename(page.id, 'artifact');
                                      else if (e.key === 'Escape') setRenamingId(null);
                                    }}
                                    onBlur={() => commitRename(page.id, 'artifact')}
                                    className="bg-sthira-surface border border-sthira-border text-sthira-text px-1 py-0.5 rounded text-[11px] w-full outline-hidden"
                                  />
                                ) : (
                                  <span className="truncate text-[11px] flex items-center gap-1">
                                    <span>{page.title || 'Untitled note'}</span>
                                    {isPagePinned && (
                                      <span className="text-[10px] shrink-0">📌</span>
                                    )}
                                  </span>
                                )}
                              </div>

                              <div className="flex items-center gap-1 shrink-0 relative" data-menu-container>
                                {/* Quiet pin hover button */}
                                <button
                                  type="button"
                                  data-testid={`pin-btn-${page.id}`}
                                  onClick={(e) => handleTogglePin(page.id, 'note', isPagePinned, e)}
                                  title={isPagePinned ? 'Unpin note' : 'Pin note'}
                                  className={`p-0.5 rounded hover:bg-sthira-surface-muted cursor-pointer transition-colors ${
                                    isPagePinned
                                      ? 'opacity-100 text-amber-600 dark:text-amber-400'
                                      : 'opacity-0 group-hover/page:opacity-100 text-sthira-text-muted hover:text-sthira-text'
                                  }`}
                                >
                                  <Pin className={`w-3 h-3 ${isPagePinned ? 'rotate-45' : ''}`} />
                                </button>

                                {/* Phase 17: unified Page Action Menu (Link / Move / Create / Detach / Duplicate / Convert / Copy / Delete) */}
                                <span className="opacity-0 group-hover/page:opacity-100 focus-within:opacity-100 transition-opacity">
                                  <PageActionMenu
                                  variant="row"
                                  align="right"
                                  triggerTestId={`btn-page-menu-${page.id}`}
                                  artifactId={page.id}
                                  artifactTitle={page.title || 'Untitled note'}
                                  projectId={proj.id}
                                  onRename={() =>
                                    startInlineRename(page.id, page.title || 'Untitled note', 'artifact')
                                  }
                                  onLinkProjectRequested={() =>
                                    setAddToProjectTarget({
                                      id: page.id,
                                      title: page.title || 'Untitled Note',
                                    })
                                  }
                                  onChanged={async () => {
                                    await loadTree();
                                  }}
                                  onOpenArtifact={(id, pid) => onOpenArtifact(id, pid ?? null)}
                                  onDeleted={async () => {
                                    await loadTree();
                                    if (activeArtifactId === page.id) onNavigateHome();
                                  }}
                                  />
                                </span>
                              </div>
                            </div>
                          );
                        })}

                        <button
                          type="button"
                          data-testid="btn-new-page-in-project"
                          onClick={(e) => handleCreatePageInProject(proj.id, e)}
                          className="flex items-center gap-1.5 px-2 py-1 w-full text-[11px] text-sthira-text-subtle hover:text-sthira-text hover:bg-sthira-surface-muted rounded-md transition-colors cursor-pointer"
                        >
                          <Plus className="w-3 h-3" />
                          <span>New Page</span>
                        </button>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* 2. PAGES SECTION */}
        <div>
          <div className="sidebar-group-heading">
            <span className="text-[11px] font-bold text-sthira-text-subtle uppercase tracking-wider">
              Pages
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                data-testid="btn-view-all-notes"
                onClick={() => onNavigateWorkspaceIndex?.('notes')}
                className="text-[10px] text-sthira-text-muted hover:text-sthira-text hover:underline cursor-pointer font-medium"
              >
                View all
              </button>
              <button
                type="button"
                data-testid="btn-new-loose-note"
                onClick={handleCreateLooseNote}
                title="New Page"
                className="p-0.5 rounded hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text transition-colors cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          {((sidebarItems?.notes?.length ?? 0) === 0 && (tree?.unassociated_pages?.length ?? 0) === 0) ? (
            <div className="px-2 py-2 text-[11px] text-sthira-text-subtle italic">
              No pages yet
            </div>
          ) : (
            <div className="space-y-0.5">
              {(sidebarItems?.notes?.length ? sidebarItems.notes : (tree?.unassociated_pages || []).slice(0, 7).map(n => ({
                id: n.id,
                title: n.title,
                item_type: 'note',
                is_pinned: !!pinnedIds[n.id],
                last_accessed_at: n.updated_at,
                updated_at: n.updated_at,
                project_id: null,
                project_name: null,
              }))).slice(0, 7).map((note) => {
                const isActive = currentView === 'focus' && activeArtifactId === note.id;
                const isPinned = note.is_pinned ?? !!pinnedIds[note.id];

                return (
                  <div
                    key={note.id}
                    {...navigationRowProps}
                    data-just-created={recentCreatedId === note.id ? 'true' : undefined}
                      onClick={() => onOpenArtifact(note.id, note.project_id)}
                    className={`sthira-motion-reveal group/note flex items-center justify-between px-2 py-1.5 rounded-lg cursor-pointer transition-colors ${
                      isActive
                        ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs border border-transparent dark:border-sthira-border-strong'
                        : 'text-sthira-text hover:bg-sthira-surface-muted hover:text-sthira-text'
                    }`}
                  >
                    <div className="flex items-center gap-2 min-w-0 flex-1">
                      <FileText className={`w-3.5 h-3.5 shrink-0 ${isActive ? 'text-sthira-on-primary' : 'text-sthira-text-muted'}`} />
                      {renamingId === note.id ? (
                        <input
                          type="text"
                          autoFocus
                          data-testid={`input-rename-loose-page-${note.id}`}
                          value={renamingText}
                          onClick={(e) => e.stopPropagation()}
                          onChange={(e) => setRenamingText(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') commitRename(note.id, 'artifact');
                            else if (e.key === 'Escape') setRenamingId(null);
                          }}
                          onBlur={() => commitRename(note.id, 'artifact')}
                          className="px-1.5 py-0.5 text-xs rounded border border-sthira-primary bg-sthira-surface text-sthira-text outline-none w-28"
                        />
                      ) : (
                        <span className="truncate text-xs flex items-center gap-1 font-medium">
                          <span>{note.title || 'Untitled Note'}</span>
                          {isPinned && (
                            <span
                              data-testid={`pinned-chip-${note.id}`}
                              className="text-[10px] shrink-0"
                              title="Pinned"
                            >
                              📌
                            </span>
                          )}
                        </span>
                      )}
                    </div>

                    <div
                      className="flex items-center gap-1 shrink-0 relative"
                      data-menu-container
                    >
                      {note.project_name && (
                        <span className={`text-[11px] px-1 rounded truncate max-w-[70px] ${isActive ? 'text-sthira-on-primary' : 'bg-sthira-surface-muted text-sthira-text-muted'}`}>
                          {note.project_name}
                        </span>
                      )}

                      {/* Quiet pin hover button */}
                      <button
                        type="button"
                        data-testid={`pin-btn-${note.id}`}
                        onClick={(e) => handleTogglePin(note.id, 'note', isPinned, e)}
                        title={isPinned ? 'Unpin note' : 'Pin note'}
                        className={`p-0.5 rounded hover:bg-sthira-surface-muted cursor-pointer transition-colors ${
                          isPinned
                            ? 'opacity-100 text-amber-600 dark:text-amber-400'
                            : 'opacity-0 group-hover/note:opacity-100 text-sthira-text-muted hover:text-sthira-text'
                        }`}
                      >
                        <Pin className={`w-3 h-3 ${isPinned ? 'rotate-45' : ''}`} />
                      </button>
                      {/* Phase 17: unified Page Action Menu (hover-revealed) */}
                      <span className="opacity-0 group-hover/note:opacity-100 focus-within:opacity-100 transition-opacity">
                        <PageActionMenu
                          variant="row"
                          align="right"
                          triggerTestId={`btn-loose-page-menu-${note.id}`}
                          artifactId={note.id}
                          artifactTitle={note.title || 'Untitled note'}
                          projectId={null}
                          onLinkProjectRequested={() =>
                            setAddToProjectTarget({
                              id: note.id,
                              title: note.title || 'Untitled Note',
                            })
                          }
                          onChanged={async () => {
                            await loadTree();
                          }}
                          onOpenArtifact={(id, pid) => onOpenArtifact(id, pid ?? null)}
                          onDeleted={async () => {
                            await loadTree();
                            if (activeArtifactId === note.id) onNavigateHome();
                          }}
                        />
                      </span>

                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

{!isPublicBeta() && <>
        {/* 3. CUSTOM OBJECTS SECTION */}
        <div>
          <div className="sidebar-group-heading">
            <span className="text-[11px] font-bold text-sthira-text-subtle uppercase tracking-wider">
              Custom Objects
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                data-testid="btn-view-all-objects"
                aria-label="View all custom objects"
                title="View all custom objects"
                onClick={() => onNavigateWorkspaceIndex?.('objects')}
                className="text-[10px] text-sthira-text-muted hover:text-sthira-text hover:underline cursor-pointer font-medium"
              >
                <ArrowUpRight size={15} />
              </button>
              <button
                type="button"
                data-testid="btn-new-custom-object-type"
                onClick={onOpenCreateObjectType}
                title="New Object Type"
                className="p-0.5 rounded hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text transition-colors cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                data-testid="btn-manage-object-types"
                onClick={onOpenObjectTypeManager}
                title="Manage Object Types & Templates"
                className="p-0.5 rounded hover:bg-sthira-surface-muted text-sthira-text-muted hover:text-sthira-text transition-colors cursor-pointer"
              >
                <Settings2 className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          <div className="space-y-0.5">
            {(sidebarItems?.objects?.length ?? 0) > 0 ? (
              (sidebarItems?.objects || []).slice(0, 7).map((obj) => {
                const isActive = currentView === 'focus' && activeArtifactId === obj.id;
                const isPinned = obj.is_pinned ?? !!pinnedIds[obj.id];
                return (
                  <div
                    key={obj.id}
                    {...navigationRowProps}
                      onClick={() => onOpenArtifact(obj.id, obj.project_id)}
                    className={`group/obj flex items-center justify-between px-2 py-1.5 rounded-lg cursor-pointer transition-colors ${
                      isActive
                        ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs border border-transparent dark:border-sthira-border-strong'
                        : 'text-sthira-text hover:bg-sthira-surface-muted hover:text-sthira-text'
                    }`}
                  >
                    <div className="flex items-center gap-2 min-w-0 flex-1">
                      <span className="text-sm shrink-0">{obj.icon || '📦'}</span>
                      <span className="truncate text-xs font-medium flex items-center gap-1">
                        <span>{obj.title}</span>
                        {isPinned && (
                          <span
                            data-testid={`pinned-chip-${obj.id}`}
                            className="text-[10px] shrink-0"
                            title="Pinned"
                          >
                            📌
                          </span>
                        )}
                      </span>
                    </div>

                    <div className="flex items-center gap-1 shrink-0">
                      <span className="text-[9px] uppercase px-1.5 py-0.2 rounded bg-sthira-border/60 text-sthira-text-muted">
                        {obj.object_type_name || 'Object'}
                      </span>
                      {/* Quiet pin button on hover */}
                      <button
                        type="button"
                        data-testid={`pin-btn-${obj.id}`}
                        onClick={(e) => handleTogglePin(obj.id, 'object', isPinned, e)}
                        title={isPinned ? 'Unpin' : 'Pin'}
                        className={`p-0.5 rounded hover:bg-sthira-surface-muted cursor-pointer transition-colors ${
                          isPinned
                            ? 'opacity-100 text-amber-600 dark:text-amber-400'
                            : 'opacity-0 group-hover/obj:opacity-100 text-sthira-text-subtle hover:text-sthira-text'
                        }`}
                      >
                        <Pin className={`w-3 h-3 ${isPinned ? 'rotate-45' : ''}`} />
                      </button>
                    </div>
                  </div>
                );
              })
            ) : (!objectTypes || objectTypes.length === 0) ? (
              <div className="px-2 py-1.5 text-[11px] text-sthira-text-subtle italic">
                No custom objects yet
              </div>
            ) : (
              (objectTypes || []).slice(0, 7).map((ot) => {
                const isActive = currentView === 'objects' && activeObjectTypeId === ot.id;
                const count = objectCounts[ot.id] ?? 0;
                const isPinned = !!pinnedIds[ot.id];
                return (
                  <div
                    key={ot.id}
                    {...navigationRowProps}
                    onClick={() => onOpenObjectCollection?.(ot.id)}
                    className={`group/ot flex items-center justify-between px-2 py-1.5 rounded-lg cursor-pointer transition-colors ${
                      isActive
                        ? 'bg-sthira-primary text-sthira-on-primary font-semibold shadow-xs border border-transparent dark:border-sthira-border-strong'
                        : 'text-sthira-text hover:bg-sthira-surface-muted hover:text-sthira-text'
                    }`}
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="text-sm shrink-0">{ot.icon}</span>
                      <span className="truncate text-xs flex items-center gap-1 font-medium">
                        <span>{ot.display_name}s</span>
                        {isPinned && (
                          <span
                            data-testid={`pinned-chip-${ot.id}`}
                            className="text-[10px] shrink-0"
                            title="Pinned"
                          >
                            📌
                          </span>
                        )}
                      </span>
                    </div>
                    <div className="flex items-center gap-1 shrink-0 relative" data-menu-container>
                      <span
                        className={`text-[10px] font-semibold px-1.5 py-0.5 rounded-md ${
                          isActive
                            ? 'bg-white/20 text-white'
                            : 'bg-sthira-surface-muted text-sthira-text-muted'
                        }`}
                      >
                        {count}
                      </span>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>

</>}
      </div>
        </>
      )}

      {/* Bottom User / Settings Bar */}
      <div className="sidebar-footer">
        <div className="flex items-center gap-1">
          <button
            type="button"
            data-guide-target="settings" aria-label="Settings"
            onClick={onOpenSettings}
            className="flex items-center gap-1.5 px-2 py-1.5 rounded-lg text-xs text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted transition-colors cursor-pointer"
          >
            <SlidersHorizontal className="w-3.5 h-3.5" />
            <span className="sidebar-settings-label">Settings</span>
          </button>

{!isPublicBeta() &&           <button
            type="button"
            data-beta-account="deferred" aria-label="Account"
            onClick={onOpenAccount}
            className="flex items-center gap-1.5 px-2 py-1.5 rounded-lg text-xs text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted transition-colors cursor-pointer"
          >
            <User className="w-3.5 h-3.5" />
            <span className="sidebar-account-label">Account</span>
          </button>}
          {onOpenTour && <button type="button" className="context-info-button sidebar-help-button" aria-label="Show page tour" title="Show page tour" onClick={onOpenTour}>
            <Compass size={16} aria-hidden="true" />
          </button>}
          {onOpenHelp && <button type="button" className="context-info-button sidebar-help-button sidebar-help-labelled" aria-label="Help" title="Workspace help" onClick={onOpenHelp}>
            <CircleHelp size={16} aria-hidden="true" /><span>Help</span>
          </button>}
        </div>

        <div className="sidebar-vault-status flex items-center gap-1.5 px-2 py-1 text-[11px] text-sthira-text-muted font-medium select-none" title={activeWorkspace ? 'Team workspace metadata' : 'Knowledge is stored in the local vault'}>
          {activeWorkspace ? <Users size={14} /> : <HardDrive size={14} />}
          <span className="sidebar-local-label">
            {activeWorkspace ? activeWorkspace.name : 'Local vault'}
          </span>
        </div>
      </div>
      {/* Add To Project Modal */}
      <AddToProjectModal
        isOpen={!!addToProjectTarget}
        artifactId={addToProjectTarget?.id || null}
        artifactTitle={addToProjectTarget?.title}
        projects={tree.projects}
        onClose={() => setAddToProjectTarget(null)}
        onAdded={async () => {
          setAddToProjectTarget(null);
          await loadTree();
        }}
      />

      {/* Project Deletion Modal */}
      <ProjectDeletionModal
        isOpen={!!projectToDelete}
        projectId={projectToDelete}
        onClose={() => setProjectToDelete(null)}
        onDeleted={async () => {
          const deletedId = projectToDelete;
          setProjectToDelete(null);
          await loadTree();
          if (activeProjectId === deletedId) {
            onNavigateHome();
          }
        }}
      />

      {/* Resizable drag handle */}
      <div
        data-testid="sidebar-resize-handle"
        role="separator"
        aria-label="Sidebar width"
        tabIndex={0}
        aria-valuemin={200}
        aria-valuemax={700}
        aria-valuenow={sidebarWidth}
        aria-orientation="vertical"
        onKeyDown={(event) => {
          if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
            event.preventDefault();
            setSidebarWidth((width) => Math.max(200, Math.min(700, width + (event.key === 'ArrowLeft' ? -8 : 8))));
          } else if (event.key === 'Home') handleResetWidth();
        }}
        onMouseDown={handleMouseDown}
        onDoubleClick={handleResetWidth}
        title="Drag to resize sidebar (Double-click to reset)"
        className={`absolute top-0 right-0 w-2 h-full cursor-col-resize z-40 transition-colors group ${
          isDragging ? 'bg-sthira-primary/20' : 'hover:bg-sthira-border/80'
        }`}
      >
        <div
          className={`w-0.5 h-full mx-auto transition-colors ${
            isDragging ? 'bg-sthira-primary/50' : 'group-hover:bg-sthira-text-subtle/60'
          }`}
        />
      </div>
    </aside>
  );
};

export default LeftSidebar;
