import {beforeEach, expect, it, vi} from 'vitest';
import {render, screen, within} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {LeftSidebar} from '../components/LeftSidebar';
import * as ipc from '../api/ipc';

vi.mock('../api/ipc', async original => ({
  ...await original<typeof ipc>(),
  getWorkspaceTree: vi.fn(),
  getSidebarItems: vi.fn(async () => ({projects: [], notes: [], objects: []})),
  listObjectTypes: vi.fn(async () => []),
  getObjectTypeCounts: vi.fn(async () => ({})),
  getProviderCatalog: vi.fn(async () => []),
}));
const page = {id:'saved-page', title:'Child saved page', artifact_type:'note', is_draft:false, updated_at:1700000000000};
const project = {id:'folder-project', name:'Field study', purpose:'Synthetic folder fixture', pages:[page], canvases:[], updated_at:1700000000000};
const openProject=vi.fn();
const openArtifact=vi.fn();
function mount() {
  return render(<LeftSidebar currentView="home" isCollapsed={false} providers={[]} onNavigateHome={()=>{}} onNavigateGraph={()=>{}} onOpenProject={openProject} onOpenArtifact={openArtifact} onOpenCanvas={()=>{}} onOpenSettings={()=>{}} onOpenAccount={()=>{}} onToggleCollapse={()=>{}}/>);
}
beforeEach(()=>{
  vi.clearAllMocks(); localStorage.clear();
  vi.mocked(ipc.getWorkspaceTree).mockResolvedValue({projects:[project],unassociated_pages:[]});
});

it('uses the visible folder itself to open and close all project children without navigating', async()=>{
  const user=userEvent.setup(); mount();
  const row=await screen.findByRole('button',{name:'Open project Field study'});
  expect(screen.queryByText('Child saved page')).not.toBeInTheDocument();
  const closedFolder=row.querySelector('svg.lucide-folder');
  expect(closedFolder).not.toBeNull();
  await user.click(closedFolder!);
  expect(screen.getByText('Child saved page')).toBeVisible();
  expect(within(row.parentElement!).getByRole('button',{name:'New Page'})).toBeVisible();
  expect(openProject).not.toHaveBeenCalled();
  const openFolder=row.querySelector('svg.lucide-folder-open');
  expect(openFolder).not.toBeNull();
  await user.click(openFolder!);
  expect(screen.queryByText('Child saved page')).not.toBeInTheDocument();
  expect(within(row.parentElement!).queryByRole('button',{name:'New Page'})).not.toBeInTheDocument();
  expect(openProject).not.toHaveBeenCalled();
});

it('keeps title navigation and child page context separate from folder expansion', async()=>{
  const user=userEvent.setup(); mount();
  const row=await screen.findByRole('button',{name:'Open project Field study'});
  await user.click(within(row).getByText('Field study'));
  expect(openProject).toHaveBeenCalledExactlyOnceWith('folder-project');
  expect(screen.queryByText('Child saved page')).not.toBeInTheDocument();
  await user.click(within(row).getByRole('button',{name:'Expand Field study'}));
  await user.click(screen.getByText('Child saved page'));
  expect(openArtifact).toHaveBeenCalledExactlyOnceWith('saved-page','folder-project');
  expect(openProject).toHaveBeenCalledTimes(1);
});

it('supports keyboard expansion, collapse and overview activation as separate actions', async()=>{
  const user=userEvent.setup(); mount();
  const row=await screen.findByRole('button',{name:'Open project Field study'});
  const folder=within(row).getByRole('button',{name:'Expand Field study'});
  folder.focus();
  await user.keyboard(' ');
  expect(folder).toHaveFocus();
  expect(folder).toHaveAttribute('aria-expanded','true');
  expect(screen.getByText('Child saved page')).toBeVisible();
  await user.keyboard('{Enter}');
  expect(folder).toHaveFocus();
  expect(folder).toHaveAttribute('aria-expanded','false');
  expect(screen.queryByText('Child saved page')).not.toBeInTheDocument();
  expect(openProject).not.toHaveBeenCalled();
  row.focus(); await user.keyboard('{Enter}');
  expect(openProject).toHaveBeenCalledExactlyOnceWith('folder-project');
});
