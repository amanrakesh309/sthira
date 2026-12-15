export type IntentType =
  | 'transient_qa'
  | 'capture_note'
  | 'capture_source'
  | 'start_research'
  | 'guided_project_init'
  | 'resume_project'
  | 'ambiguous_clarify';

export interface RouterPlan {
  intent_type: IntentType;
  title?: string | null;
  target_project_id?: string | null;
  confidence: number;
  payload: Record<string, any>;
}

export interface ApplyOutcome {
  success: boolean;
  created_id?: string | null;
  message: string;
}

export interface ProjectCardView {
  id: string;
  name: string;
  purpose: string;
  last_substantive_at: number;
  item_count: number;
  category: string;
  icon_type: 'brain' | 'code' | string;
}

export interface RecentItemView {
  id: string;
  title: string;
  item_type: 'Document' | 'Canvas' | string;
  subtitle: string;
  project_id?: string | null;
  artifact_id?: string | null;
  canvas_id?: string | null;
  timestamp: number;
}

export interface Artifact {
  id: string;
  artifact_type: 'note' | 'source' | 'snippet';
  authorship: 'user' | 'ai_generated' | 'external';
  title?: string | null;
  content_md: string;
  source_url?: string | null;
  content_hash: string;
  version: number;
  file_path?: string | null;
  last_synced_hash?: string | null;
  is_unfinished_draft: boolean;
  deleted_at?: number | null;
  created_at: number;
  updated_at: number;
  derived_from_artifact_id?: string | null;
  derivation_type?: string | null;
}

export interface SaveArtifactOutcome {
  artifact: Artifact;
  mirror_synced: boolean;
  mirror_sync_error?: string | null;
  unchanged: boolean;
  repaired_mirror_only: boolean;
}

export interface RefineArtifactOutcome {
  artifact_id: string;
  content_md: string;
  content_hash: string;
  version: number;
  change_set_id: string;
}

export interface HomeStateView {
  projects: ProjectCardView[];
  recent_items: RecentItemView[];
  loose_captures: Artifact[];
}

export interface EpistemicNodeView {
  id: string;
  artifact_id: string;
  node_type: 'question' | 'decision' | 'finding' | 'hypothesis' | 'rejected_approach';
  origin: 'user_recorded' | 'source_backed' | 'ai_inferred';
  lifecycle: 'open' | 'resolved' | 'superseded' | 'stale';
  statement: string;
  quote?: string | null;
  quote_start?: number | null;
  quote_end?: number | null;
}

export interface ProposalView {
  id: string;
  kind: string;
  reason: string;
  source_artifact_id: string;
  target_artifact_id: string;
  target_title: string;
}

export interface ArtifactContext {
  artifact: Artifact;
  epistemic_nodes: EpistemicNodeView[];
  pending_proposals: ProposalView[];
  project_id?: string | null;
  project_ids?: string[];
  is_unfinished_draft: boolean;
  derived_from_title?: string | null;
}

export type DerivationType = 'refine' | 'plan_from_research' | 'extract_ideas' | 'extract_tasks';

export type EpistemicOrigin = 'user_recorded' | 'source_backed' | 'ai_inferred';

export interface BriefClaim {
  text: string;
  origin: EpistemicOrigin;
  rendering: 'verbatim_quote' | 'deterministic_template' | 'llm_synthesis' | 'ai_prose';
  evidence_node_ids: string[];
  artifact_ids: string[];
}

export type ResumePaneHint =
  | { show: { reason: 'cold_return' | 'unfinished_draft' | 'conflicting_decisions' | 'active_session' } }
  | { collapse: { reason: 'cold_return' | 'unfinished_draft' | 'conflicting_decisions' | 'active_session' } };

export interface ResumeBrief {
  project_id: string;
  level: number;
  purpose: string;
  recent_progress: BriefClaim[];
  continuation_point?: string | null;
  primary_continuation_artifact_id?: string | null;
  conflicting_decisions: BriefClaim[];
  active_working_breadcrumb: string;
  pane_hint: ResumePaneHint;
  generation?: { mode: 'factual' | 'generated' | 'cached'; model_id: string | null; model_name: string | null; provider_name?: string | null; generated_at: number | null; notice: string | null; factual_progress?: BriefClaim[] } | null;
}

export interface NarrativeSegment {
  content: string;
  is_ai_interpretation: boolean;
  origin?: EpistemicOrigin;
  evidence_ids?: string[];
}

export interface Milestone {
  id?: string;
  seq: number;
  occurred_at: number;
  title: string;
  attribution: 'you_recorded' | 'supported_by_source' | 'sthira_inferred';
  milestone_type: string;
  artifact_id?: string | null;
  description?: string;
  evidence_ids?: string[];
}

/** Serialized by the existing Rust history module, before UI normalization. */
export interface ProjectHistoryDto {
  segments: {
    attribution: 'user_recorded' | 'source_backed' | 'ai_interpretation';
    text: string;
    evidence_ids: string[];
  }[];
  milestones: {
    id: string;
    timestamp_ms: number;
    milestone_type: string;
    attribution: 'user_recorded' | 'source_backed' | 'ai_interpretation';
    title: string;
    description: string;
    evidence_ids: string[];
  }[];
}

export interface ProjectHistory {
  project_id: string;
  narrative_segments: NarrativeSegment[];
  milestones: Milestone[];
}

export interface CanvasItemPosition {
  item_id: string;
  x: number;
  y: number;
}

export interface CanvasItemView {
  item_id: string;
  item_kind: 'artifact' | 'text' | 'frame';
  artifact_id?: string | null;
  title?: string | null;
  excerpt?: string | null;
  x: number;
  y: number;
  w?: number | null;
  h?: number | null;
  z: number;
}

export interface ArtifactLinkView {
  source_artifact_id: string;
  target_artifact_id: string;
  relationship_type: 'supports' | 'contradicts' | 'extends' | 'references';
  origin: 'user_recorded' | 'ai_inferred';
}

export interface CanvasDataView {
  id: string;
  project_id?: string | null;
  name: string;
  items: CanvasItemView[];
  links: ArtifactLinkView[];
}

export interface CanvasOpsResponse {
  canvas?: CanvasDataView | null;
  change_set_id?: string | null;
  success: boolean;
  artifact_id?: string;
  pages?: SearchResultItem[];
}

export interface GuidedProjectResult {
  project_id: string;
  artifact_id: string;
}

export interface SearchResultItem {
  id: string;
  title: string;
  kind: 'project' | 'document' | string;
  excerpt: string;
  project_id?: string | null;
}

export type CoreEvent =
  | { type: 'memory_changed'; id: string }
  | { type: 'agent_changed'; id: string }
  | { type: 'artifact_changed'; id: string }
  | { type: 'extraction_finished'; id: string }
  | { type: 'proposals_ready'; count: number }
  | { type: 'change_set_applied'; id: string }
  | { type: 'change_set_reverted'; id: string }
  | { type: 'external_edit_detected'; id: string };

export type OperationalMode = 'capture' | 'research' | 'plan' | 'act';

export type WebSearchCapability =
  | 'native'
  | 'agentic_tool_call'
  | 'engine_augmented_only'
  | 'unsupported';

export interface ProviderModelEntry {
  id: string;
  provider_id: string;
  model_identifier: string;
  display_name: string;
  context_window: number;
  supports_structured_output: boolean;
  is_enabled: boolean;
  is_default: boolean;
  web_search_capability?: WebSearchCapability;
}

export interface ModelView {
  id: string;
  provider_id: string;
  provider_name: string;
  provider_type: string;
  model_identifier: string;
  display_name: string;
  context_window: number;
  supports_structured_output: boolean;
  is_enabled: boolean;
  is_default: boolean;
  web_search_capability: WebSearchCapability;
}

export interface ProviderEntry {
  id: string;
  display_name: string;
  provider_type: string;
  base_url: string;
  has_api_key: boolean;
  is_enabled: boolean;
  models: ProviderModelEntry[];
}

export type PlanProposedAction =
  | {
      action_type: 'create_project';
      name: string;
      purpose: string;
      initial_milestones: string[];
    }
  | {
      action_type: 'add_page_to_project';
      project_id: string;
      project_name: string;
      title: string;
      content_md: string;
    }
  | {
      action_type: 'save_standalone_note';
      title: string;
      content_md: string;
    };

export interface StructuredPlanPreview {
  mode: OperationalMode;
  provider_id: string;
  model_id: string;
  summary: string;
  identified_phases: string[];
  open_questions: string[];
  proposed_actions: PlanProposedAction[];
}

export type RouteOutcome =
  | { status: 'direct_captured'; artifact_id: string }
  | ({ status: 'structured_preview' } & StructuredPlanPreview)
  | { status: 'standard_plan'; plan: RouterPlan };

export interface WorkspaceTreePage {
  id: string;
  title: string;
  artifact_type: string;
  is_draft: boolean;
  updated_at: number;
}

export interface WorkspaceTreeCanvas {
  id: string;
  name: string;
  created_at: number;
}

export interface WorkspaceTreeProject {
  id: string;
  name: string;
  purpose: string;
  pages: WorkspaceTreePage[];
  canvases: WorkspaceTreeCanvas[];
  updated_at: number;
}

export interface WorkspaceTree {
  projects: WorkspaceTreeProject[];
  unassociated_pages: WorkspaceTreePage[];
}

export type PropertyType =
  | 'text'
  | 'number'
  | 'boolean'
  | 'select'
  | 'multiselect'
  | 'date'
  | 'url';

export interface PropertyDefinition {
  key: string;
  label: string;
  property_type: PropertyType;
  options?: string[];
  required?: boolean;
  default_value?: any;
}

export interface ObjectType {
  id: string;
  display_name: string;
  icon: string;
  color: string;
  schema: PropertyDefinition[];
  is_system: boolean;
  created_at: number;
  /** Phase 16: Human-readable description of what this type represents. */
  description?: string;
  /** Phase 16: Default Markdown body skeleton for new instances. */
  default_template_md?: string;
}

/**
 * Phase 16: A named, reusable preset for an object type.
 *
 * `ObjectTypeDefinition` in the product spec maps 1:1 onto `ObjectType`.
 */
export interface ObjectTemplate {
  id: string;
  object_type_id: string;
  name: string;
  icon: string;
  is_default: boolean;
  properties_preset: Record<string, any>;
  body_template_md: string;
  created_at: number;
}

export interface ObjectInstance {
  artifact_id: string;
  object_type_id: string;
  properties: Record<string, any>;
  updated_at: number;
}

export interface ObjectItem {
  artifact_id: string;
  title: string;
  content_md: string;
  object_type_id: string;
  properties: Record<string, any>;
  project_id?: string | null;
  updated_at: number;
}

export interface ArtifactSummary {
  id: string;
  title: string;
  artifact_type: string;
  updated_at: number;
}

export interface ProjectDeletionImpact {
  project_id: string;
  project_name: string;
  exclusive_artifacts: ArtifactSummary[];
  shared_artifacts: ArtifactSummary[];
}

export interface GraphNode {
  id: string;
  label: string;
  kind: 'project' | 'artifact' | 'object';
  item_count?: number;
  authorship?: string;
  draft_status?: boolean;
  object_type?: string;
  color?: string;
  icon?: string;
  project_id?: string | null;
}

export interface GraphEdge {
  source: string;
  target: string;
  relationship: string;
}

export interface KnowledgeGraphData {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface WebSearchResultItem {
  title: string;
  url: string;
  snippet: string;
  score?: number;
}

export interface SearchProviderEntry {
  id: string;
  display_name: string;
  provider_type: 'searxng' | 'brave' | 'duckduckgo' | 'duckduckgo_scraper' | 'tavily' | string;
  endpoint_url: string;
  api_key?: string | null;
  has_api_key?: boolean;
  is_enabled: boolean;
  is_default: boolean;
}

/**
 * Phase 19: a single verified quote grounded against retrieved evidence.
 * Mirrors `sthira_core::engines::research_engine::WebResearchFinding`.
 */
export interface WebResearchFinding {
  statement: string;
  quote: string;
  source_url: string;
  domain: string;
  title: string;
  favicon_url: string;
  quote_start?: number | null;
  quote_end?: number | null;
}

/** Mirrors `sthira_core::search::ScrapedWebDocument`. */
export interface ScrapedWebDocument {
  url: string;
  title: string;
  content_md: string;
  published_date?: string | null;
}

/**
 * Phase 19: the full result of a research run.
 * Mirrors `sthira_core::engines::research_engine::WebResearchResult`.
 */
export interface WebResearchResult {
  query: string;
  title?: string;
  search_queries_used: string[];
  documents: ScrapedWebDocument[];
  findings: WebResearchFinding[];
  evidence_gaps?: string[];
  open_questions?: string[];
  synthesized_markdown: string;
  /** Which evidence path actually ran (local vault vs. live web). */
  mode_used: WebSearchMode;
  search_status?: string;
  search_provider?: string | null;
  search_diagnostics?: {
    attempted_queries: string[];
    skipped_query_count: number;
    terminal_error?: string | null;
    retry_after_seconds?: number | null;
  } | null;
  external_sources_count?: number;
  matching_vault_artifacts?: string[];
  /** Ordered progress stages, replayable by the UI. */
  stages: ResearchStage[];
  /** Numbered citation index backing `[Source N]` markers. */
  sources: ResearchSource[];
}

export type ProgressiveStreamChunk =
  | { type: 'text_token'; payload: string }
  | {
      type: 'plan_phase';
      payload: {
        phase_number: number;
        title: string;
        milestones: string[];
        prerequisites: string[];
      };
    }
  | {
      type: 'decision_point';
      payload: {
        id: string;
        question: string;
        options: string[];
        recommended?: string | null;
      };
    }
  | {
      type: 'comparison_row';
      payload: {
        criteria: string;
        aspect_a: string;
        aspect_b: string;
        verdict?: string | null;
      };
    }
  | {
      type: 'complete';
      payload: {
        total_tokens: number;
        duration_ms: number;
        basis_fingerprint: string;
      };
    }
  | {
      type: 'fallback_notice';
      payload: {
        reason: string;
      };
    };

export interface PlanPhase {
  phase_number: number;
  title: string;
  milestones: string[];
  prerequisites: string[];
}

export interface DecisionPoint {
  id: string;
  question: string;
  options: string[];
  recommended?: string | null;
}

export interface ComparisonRow {
  criteria: string;
  aspect_a: string;
  aspect_b: string;
  verdict?: string | null;
}

export interface StreamMetrics {
  total_tokens: number;
  duration_ms: number;
  basis_fingerprint: string;
}

export type StreamStatus = 'idle' | 'streaming' | 'completed' | 'degraded_to_markdown';

export interface SidebarItem {
  id: string;
  title: string;
  item_type: 'project' | 'note' | 'object' | string;
  is_pinned: boolean;
  last_accessed_at: number;
  updated_at: number;
  project_id?: string | null;
  project_name?: string | null;
  object_type_id?: string | null;
  object_type_name?: string | null;
  icon?: string | null;
  color?: string | null;
}

export interface SidebarItemsResponse {
  projects: SidebarItem[];
  notes: SidebarItem[];
  objects: SidebarItem[];
}

export interface WorkspaceCounts {
  all: number;
  projects: number;
  notes: number;
  objects: number;
  standalone: number;
}

export interface WorkspaceIndexItem {
  id: string;
  title: string;
  entity_type: 'project' | 'note' | 'object' | string;
  description?: string | null;
  is_pinned: boolean;
  last_accessed_at: number;
  updated_at: number;
  created_at: number;
  project_id?: string | null;
  project_name?: string | null;
  standalone: boolean;
  item_count?: number | null;
  object_type_id?: string | null;
  object_type_name?: string | null;
  icon?: string | null;
  color?: string | null;
}

export interface WorkspaceIndexData {
  counts: WorkspaceCounts;
  items: WorkspaceIndexItem[];
}

/**
 * Tabs available in the All Files (formerly Workspace Index) view.
 *
 * `standalone` is intentionally NOT a tab: standalone notes are already part of the
 * `notes` dataset and are surfaced there through the `NoteScopeFilter` toggle instead.
 * (`WorkspaceCounts.standalone` is still returned by `cmd_get_workspace_index` and
 * powers that filter chip's count.)
 */
export type WorkspaceIndexTab = 'all' | 'projects' | 'notes' | 'objects';

/** Scope toggle applied inside the Pages tab. */
export type NoteScopeFilter = 'all' | 'projects' | 'standalone';

/** Sort order applied inside the Pages tab. Pinned notes always float first. */
export type NoteSortKey = 'updated' | 'created' | 'title_asc' | 'title_desc';
export type ExplorePlanTab = 'research' | 'plan' | 'trackers' | 'digests';

// ---------------------------------------------------------------------------
// Phase 18: Continuous & Scheduled Research / Planning Topics
// ---------------------------------------------------------------------------

export type ScheduledTopicType = 'research' | 'plan';
export type ScheduledTopicCadence = 'daily' | 'weekly' | 'manual';

export interface ScheduledTopicRunView {
  id: string;
  artifact_id: string;
  artifact_title: string;
  sources_scraped_count: number;
  executed_at: number;
}

export interface ScheduledTopicView {
  id: string;
  title: string;
  prompt_query: string;
  topic_type: ScheduledTopicType;
  project_id?: string | null;
  project_name?: string | null;
  cadence: ScheduledTopicCadence;
  model_id?: string | null;
  search_provider_id?: string | null;
  is_active: boolean;
  last_run_at?: number | null;
  created_at: number;
  /** Phase 18.1: `"HH:MM"` (UTC) firing time, or null for a rolling interval. */
  schedule_time?: string | null;
  /** Phase 18.1: ISO weekday anchor (0=Monday .. 6=Sunday) for weekly topics. */
  schedule_weekday?: number | null;
  /** Phase 18.1: next expected wall-clock firing. */
  next_run_at?: number | null;
  /** Phase 18.1: human-readable schedule summary. */
  schedule_label?: string | null;
  /** Past run artifacts, newest first. */
  runs: ScheduledTopicRunView[];
}

export interface CreateScheduledTopicInput {
  title: string;
  prompt_query: string;
  topic_type: ScheduledTopicType;
  project_id?: string | null;
  cadence?: ScheduledTopicCadence;
  model_id?: string | null;
  search_provider_id?: string | null;
  /** Phase 18.1: `"HH:MM"` (UTC) time of day to fire at. */
  schedule_time?: string | null;
  /** Phase 18.1: ISO weekday anchor (0=Monday .. 6=Sunday) for weekly topics. */
  schedule_weekday?: number | null;
}

/** Emitted on `sthira://scheduled-topic-ready` when an autonomous run completes. */
export interface ScheduledTopicReadyEvent {
  topic_id: string;
  topic_title: string;
  artifact_id: string;
  topic_type: string;
}

// ---------------------------------------------------------------------------
// Phase 19: Center-Workspace Research Pipeline
// ---------------------------------------------------------------------------

/** How far the research pipeline may reach for evidence. */
export type WebSearchMode = 'local_vault_only' | 'auto' | 'always_search';

/** A single ordered progress step streamed from the research pipeline. */
export interface ResearchStage {
  /** `vault` | `searching` | `scraped` | `synthesizing` | `done` */
  stage: string;
  message: string;
}

/** A numbered, citable evidence source rendered as `[Source N]`. */
export interface ResearchSource {
  index: number;
  url: string;
  domain: string;
  title: string;
  favicon_url: string;
}

/**
 * Live state of a streaming document run, owned by `App` so the banner and the live
 * stream can be rendered inside the full-width center `FocusView`.
 *
 * Phase 20: generalised from research-only to cover both `research` (pipeline stages
 * streamed from the Rust engine) and `plan` (LLM tokens streamed into the page).
 */
export interface DocumentRunState {
  artifactId: string;
  query: string;
  /** Which generator produced this run. */
  kind: 'research' | 'plan';
  /** Only meaningful for `research` runs. */
  mode?: WebSearchMode;
  status: 'running' | 'done' | 'error' | 'warning';
  search_status?: string;
  external_sources_count?: number;
  /** Research was retained in the conversation because the page changed. */
  recoveredResearch?: boolean;
  /** Latest progress banner text, e.g. `Searching web for "..." via SearXNG...`. */
  message: string;
  /** Live accumulated markdown for token-streamed (`plan`) runs. */
  streamedMarkdown: string;
  /** Bumped when generation finishes; refresh the conversation and any saved body. */
  refreshToken: number;
  error?: string | null;
}

/**
 * @deprecated Phase 20 superseded this with {@link DocumentRunState}, which also covers
 * `plan` runs. Kept as an alias so older call sites keep type-checking.
 */
export type ResearchRunState = DocumentRunState;

export function generateSmartGoalTitle(raw: string): string {
  const stopWords = new Set([
    'a', 'an', 'the', 'and', 'or', 'but', 'if', 'in', 'on', 'at', 'to', 'for', 'with',
    'about', 'against', 'between', 'into', 'through', 'during', 'before', 'after',
    'above', 'below', 'from', 'up', 'down', 'out', 'off', 'over', 'under', 'find',
    'me', 'ways', 'i', 'can', 'how', 'what', 'why', 'who', 'where', 'when', 'is',
    'are', 'was', 'were', 'be', 'been', 'being', 'have', 'has', 'had', 'do', 'does',
    'did', 'will', 'would', 'shall', 'should', 'may', 'might', 'must', 'could',
    'please', 'help', 'need', 'want', 'tell', 'show'
  ]);
  const words = raw.split(/[^a-zA-Z0-9]+/).filter(Boolean);
  const keyWords = words.filter((w) => !stopWords.has(w.toLowerCase())).slice(0, 5);
  const chosen = keyWords.length > 0 ? keyWords : words.slice(0, 5);
  if (chosen.length === 0) return 'Strategic Plan';
  return chosen.map((w) => w.charAt(0).toUpperCase() + w.slice(1).toLowerCase()).join(' ');
}


/** Objects, sources and snippets retain their artifact identity when linked. */
export interface EntityRef {
  kind: 'artifact' | 'project';
  id: string;
}

export interface WorkspaceEntity extends EntityRef {
  title: string;
  type_label: string;
  project_id: string | null;
}

export interface WorkspaceEntityDetail {
  entity: WorkspaceEntity;
  content_md: string;
  description: string;
  members: WorkspaceEntity[];
  object_instance?: ObjectInstance | null;
  object_type?: ObjectType | null;
}

export interface WorkspaceConnection {
  id: string;
  source: WorkspaceEntity;
  target: WorkspaceEntity;
  created_at: number;
  relationship?: 'references' | 'derived_from';
}

export type ProjectItemRole = 'member' | 'reference' | 'backlink';
export interface ProjectContentItem {
  id: string;
  kind: 'artifact' | 'project' | 'canvas';
  title: string;
  item_type: 'note' | 'source' | 'snippet' | 'object' | 'canvas' | 'project';
  description: string;
  project_id: string | null;
  object_type_id: string | null;
  object_type_name: string | null;
  icon: string | null;
  color: string | null;
  created_at: number;
  updated_at: number;
  is_draft: boolean;
  roles: ProjectItemRole[];
  item_count: number | null;
}
export interface ProjectOverviewData {
  project: { id: string; name: string; purpose: string; status: 'active' | 'paused' | 'archived'; created_at: number; last_substantive_at: number };
  items: ProjectContentItem[];
}

