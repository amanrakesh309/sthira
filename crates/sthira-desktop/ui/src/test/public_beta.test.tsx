import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { LeftSidebar } from '../components/LeftSidebar';
import { UniversalInputBar } from '../components/UniversalInputBar';
import { WorkflowSettingsPanel } from '../components/WorkflowSettingsPanel';
import { ModelSettingsModal } from '../components/ModelSettingsModal';
import { FocusView } from '../components/FocusView';
import { WorkspaceGuide } from '../components/WorkspaceGuide';
import { pageTours } from '../components/workspaceGuideContent';
import { HomeView } from '../components/HomeView';
import { ProjectOverviewView } from '../views/ProjectOverviewView';
import { AgentTasksProvider, useAgentTasks } from '../context/AgentTasksContext';
import { defaultWorkflowSettings } from '../api/workflowSettings';
const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class { onmessage = () => {}; } }));
vi.mock('@tauri-apps/api/event', () => ({listen: vi.fn(async()=>()=>{})}));
const sidebar = {currentView:'home' as const,isCollapsed:false,onNavigateHome:vi.fn(),onNavigateGraph:vi.fn(),onOpenProject:vi.fn(),onOpenArtifact:vi.fn(),onOpenCanvas:vi.fn(),onOpenSearch:vi.fn(),onOpenSettings:vi.fn(),onOpenAccount:vi.fn(),onToggleCollapse:vi.fn(),onNavigateAgent:vi.fn(),onNavigateMemory:vi.fn(),onNavigateExplorePlan:vi.fn(),onOpenCreateWorkspace:vi.fn(),onOpenJoinWorkspace:vi.fn(),onSelectPersonal:vi.fn(),onSelectWorkspace:vi.fn()};
beforeEach(()=>{
 vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','1');invoke.mockReset();
 invoke.mockImplementation(async(command,args)=>{
  if(command==='cmd_get_workflow_settings')return defaultWorkflowSettings();
  if(command==='cmd_get_project_overview')return {project:{id:'beta-project',name:'Saved project',purpose:'Keep this project brief.',status:'active',created_at:0,last_substantive_at:0},items:[]};
  if(command==='cmd_get_workspace_tree')return {projects:[],unassociated_pages:[]};
  if(command==='cmd_get_sidebar_items')return {projects:[],notes:[],objects:[]};
  if(command==='cmd_get_object_type_counts')return {};
  if(command==='cmd_get_credential_storage_status')return {message:null,migrationRequired:false};
  if(command==='cmd_create_page')return {id:'beta-page'};
  if(command==='cmd_save_artifact')return {id:'beta-page',title:args.title,content_md:args.contentMd};
  if(command==='cmd_get_object_instance')return null;
  if(command==='cmd_get_workspace_connections')return {outgoing:[],incoming:[]};
  if(command==='cmd_get_artifact_context')return {artifact:{id:'saved',title:'Existing knowledge',artifact_type:'note',authorship:'user',content_md:'# Existing knowledge\n\nKeep this saved body.',version:2,is_unfinished_draft:false,created_at:0,updated_at:0},project_id:null,epistemic_nodes:[],pending_proposals:[],is_unfinished_draft:false};
  return [];
 });
});
afterEach(()=>vi.unstubAllEnvs());
describe('personal public-beta presentation with mocked native API',()=>{
 it('keeps beta Home focused on offline work without an AI onboarding entry',async()=>{
  const guide=vi.fn();
  render(<HomeView homeState={{projects:[],loose_captures:[],recent_items:[{id:'old-canvas',title:'Stored canvas',subtitle:'',item_type:'Canvas',canvas_id:'canvas',timestamp:0}]}} onOpenProject={vi.fn()} onOpenArtifact={vi.fn()} onOpenCanvas={vi.fn()} onRefresh={vi.fn()} onOpenFlow={vi.fn()} onStartFirstUse={guide}/>);
  expect(screen.queryByText('Stored canvas')).not.toBeInTheDocument();
  expect(screen.queryByText(/research or planning workspace/)).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Start a project'})).not.toBeInTheDocument();expect(guide).not.toHaveBeenCalled();
 });
 for(const collapsed of [false,true])it(`hides pilot navigation and account switching (${collapsed?'collapsed':'expanded'})`,async()=>{
  render(<LeftSidebar {...sidebar} isCollapsed={collapsed}/>);
  await screen.findByTestId(collapsed?'nav-workspace-index-collapsed':'nav-workspace-index');
  for(const id of ['nav-agent','nav-memory','nav-explore-plan','nav-knowledge-graph','nav-canvas','nav-explore-plan-collapsed','nav-knowledge-graph-collapsed','nav-canvas-collapsed'])expect(screen.queryByTestId(id)).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Account'})).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:/Join workspace|Create workspace|Custom Objects/})).not.toBeInTheDocument();
 });
 it('keeps development pilot navigation available',async()=>{
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');render(<LeftSidebar {...sidebar}/>);
  expect(await screen.findByTestId('nav-agent')).toBeInTheDocument();expect(screen.getByTestId('nav-memory')).toBeInTheDocument();expect(screen.queryByTestId('nav-canvas')).not.toBeInTheDocument();
 });
 it('keeps Capture available and keyboard cycling cannot select a hidden generation mode',async()=>{
  const open=vi.fn();render(<UniversalInputBar onOpenArtifact={open}/>);
  const input=screen.getByRole('textbox',{name:'Your thought or question'});fireEvent.change(input,{target:{value:'My beta capture'}});fireEvent.keyDown(input,{key:'Tab'});
  expect(screen.getByText('Capture',{selector:'.composer-capture-label'})).toBeInTheDocument();
  expect(screen.queryByRole('button',{name:/^Workflow:/})).not.toBeInTheDocument();
  for(const name of ['Research','Plan','Draft'])expect(screen.queryByRole('button',{name})).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole('button',{name:'Submit input'}));await waitFor(()=>expect(open).toHaveBeenCalledWith('beta-page',null));
  expect(invoke).toHaveBeenCalledWith('cmd_create_page',expect.anything());expect(invoke).toHaveBeenCalledWith('cmd_save_artifact',expect.objectContaining({contentMd:expect.stringContaining('My beta capture')}));
 });
 it('does not offer AI workflow activation or load the local Resume pack',async()=>{
  render(<WorkflowSettingsPanel providers={[]}/>);expect(screen.queryByRole('checkbox',{name:'Enable Draft'})).not.toBeInTheDocument();
  for(const name of ['Enable Research','Enable Plan','Enable Workspace agent','Enable Document chat'])expect(screen.queryByRole('checkbox',{name})).not.toBeInTheDocument();
  expect(invoke.mock.calls.some(([name])=>name==='cmd_get_resume_settings'||name==='cmd_get_resume_pack_status')).toBe(false);
 });
 it('coerces a stale deferred Settings link and never loads search-provider configuration',async()=>{
  render(<ModelSettingsModal isOpen onClose={vi.fn()} onVaultMutated={vi.fn()} initialTab="agents"/>);
  await screen.findByRole('navigation',{name:'Settings categories'});
  for(const name of ['Agent connections','Templates','Search','Speech input'])expect(screen.queryByRole('button',{name})).not.toBeInTheDocument();
  expect(screen.getByRole('button',{name:'AI & Models'})).toHaveAttribute('aria-current','page');
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith('cmd_get_provider_catalog'));
  expect(invoke.mock.calls.some(([name])=>name==='cmd_get_search_providers')).toBe(false);
 });
 it('opens saved pages as editable content without exposing AI editing or loading conversation state',async()=>{
  render(<FocusView artifactId="saved" onBack={vi.fn()} onOpenCanvas={vi.fn()}/>);
  expect(await screen.findByRole('textbox',{name:'Document content'})).toHaveTextContent('Keep this saved body.');
  for(const name of ['Conversation','Suggest a title','Refine','Derive','Structure','Resume'])expect(screen.queryByRole('button',{name})).not.toBeInTheDocument();
  expect(invoke.mock.calls.some(([name])=>name==='cmd_get_document_conversation')).toBe(false);
 });
 it('keeps project page creation available without an outcome-generation entry',async()=>{
  render(<ProjectOverviewView projectId="beta-project" onBack={vi.fn()} onOpenArtifact={vi.fn()} onOpenCanvas={vi.fn()} onOpenProject={vi.fn()}/>);
  await screen.findByRole('heading',{name:'Saved project'});
  expect(screen.getByRole('button',{name:'New page'})).toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Create an outcome'})).not.toBeInTheDocument();
  expect(invoke.mock.calls.some(([name])=>String(name).includes('outcome'))).toBe(false);
 });
 it('does not poll saved agent tasks',async()=>{
  function Tasks(){const value=useAgentTasks();return <p>{value.loading?'loading':`tasks:${value.tasks.length}`}</p>;}
  render(<AgentTasksProvider><Tasks/></AgentTasksProvider>);await screen.findByText('tasks:0');expect(invoke.mock.calls.some(([name])=>name==='cmd_list_agent_tasks')).toBe(false);
 });
 it('keeps beta model tours honest about deferred AI work',()=>{
  render(<WorkspaceGuide entry="tour" initialTour={pageTours.settings} onClose={vi.fn()}/>);
  expect(screen.getByRole('dialog',{name:'Connect a model'})).toBeInTheDocument();
  expect(screen.queryByText(/guided project outcomes/)).not.toBeInTheDocument();
  expect(screen.queryByText(/Web research also needs/)).not.toBeInTheDocument();
 });
 it('rejects direct Help links to deferred features in this profile',async()=>{
  vi.resetModules();const help=await import('../components/workspaceHelpArticles');
  expect(help.isHelpArticleId('agent')).toBe(false);expect(help.isHelpArticleId('teamRecovery')).toBe(false);expect(help.helpArticleIds).not.toContain('workspaces');expect(help.isHelpArticleId('first_outcome')).toBe(false);
  expect(help.getLinkedHelpArticle('synthesis-templates.md')).toBeUndefined();expect(help.getLinkedHelpArticle('cli-and-mcp.md')).toBeUndefined();expect(help.getLinkedHelpArticle('document-tabs.md')).toBe('pages');
 });
});
