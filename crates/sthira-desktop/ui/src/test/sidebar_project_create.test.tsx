import {beforeEach, expect, it, vi} from 'vitest';
import {render, screen, waitFor, within} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {LeftSidebar} from '../components/LeftSidebar';
import * as ipc from '../api/ipc';

vi.mock('../api/ipc', async original => ({
  ...await original<typeof ipc>(),
  getWorkspaceTree: vi.fn(async () => ({projects: [], unassociated_pages: []})),
  getSidebarItems: vi.fn(async () => ({projects: [], notes: [], objects: []})),
  listObjectTypes: vi.fn(async () => []), getObjectTypeCounts: vi.fn(async () => ({})),
  getProviderCatalog: vi.fn(async () => []), createProject: vi.fn(),
}));

const project = {id:'created-project', name:'Field study', purpose:'Compare notes.\nKeep a decision log.', pages:[], canvases:[], updated_at:1700000000000};
const openProject=vi.fn();
function mount() {
  return render(<LeftSidebar currentView="home" isCollapsed={false} providers={[]} onNavigateHome={()=>{}} onNavigateGraph={()=>{}} onOpenProject={openProject} onOpenArtifact={()=>{}} onOpenCanvas={()=>{}} onOpenSettings={()=>{}} onOpenAccount={()=>{}} onToggleCollapse={()=>{}}/>);
}
beforeEach(()=>{vi.clearAllMocks(); localStorage.clear(); vi.mocked(ipc.createProject).mockResolvedValue(project);});

it('opens project creation outside the narrow sidebar with multiline details and opens the created overview', async()=>{
  const user=userEvent.setup(); mount();
  await user.click(screen.getByRole('button',{name:'New Project'}));
  const dialog=screen.getByRole('dialog',{name:'New project'});
  expect(dialog.closest('aside')).toBeNull();
  const name=within(dialog).getByRole('textbox',{name:'Project name'});
  expect(name).toHaveFocus();
  const purpose=within(dialog).getByRole('textbox',{name:'Project purpose (optional)'});
  expect(purpose.tagName).toBe('TEXTAREA');
  await user.type(name,'  Field study  ');
  await user.type(purpose,'Compare notes.{Enter}Keep a decision log.');
  await user.click(within(dialog).getByRole('button',{name:'Create project'}));
  await waitFor(()=>expect(openProject).toHaveBeenCalledWith('created-project'));
  expect(ipc.createProject).toHaveBeenCalledWith('Field study','Compare notes.\nKeep a decision log.');
  expect(screen.queryByRole('dialog',{name:'New project'})).not.toBeInTheDocument();
});

it('retains entered details after failure and allows an explicit retry', async()=>{
  vi.mocked(ipc.createProject).mockRejectedValueOnce(new Error('QA storage unavailable'));
  const user=userEvent.setup(); mount();
  await user.click(screen.getByRole('button',{name:'New Project'}));
  const dialog=screen.getByRole('dialog',{name:'New project'});
  await user.type(within(dialog).getByRole('textbox',{name:'Project name'}),'Field study');
  await user.type(within(dialog).getByRole('textbox',{name:'Project purpose (optional)'}),'Keep these details.');
  await user.click(within(dialog).getByRole('button',{name:'Create project'}));
  expect(await within(dialog).findByRole('alert')).toHaveTextContent('QA storage unavailable');
  expect(within(dialog).getByRole('textbox',{name:'Project name'})).toHaveValue('Field study');
  expect(within(dialog).getByRole('textbox',{name:'Project purpose (optional)'})).toHaveValue('Keep these details.');
  expect(openProject).not.toHaveBeenCalled();
  await user.click(within(dialog).getByRole('button',{name:'Create project'}));
  await waitFor(()=>expect(openProject).toHaveBeenCalledWith('created-project'));
});

it('contains keyboard focus and preserves a cancelled form until it is reopened', async()=>{
  const user=userEvent.setup(); mount();
  const trigger=screen.getByRole('button',{name:'New Project'});
  await user.click(trigger);
  const dialog=screen.getByRole('dialog',{name:'New project'});
  await user.type(within(dialog).getByRole('textbox',{name:'Project name'}),'Unfinished idea');
  await user.tab({shift:true});
  expect(within(dialog).getByRole('button',{name:'Close new project'})).toHaveFocus();
  await user.tab({shift:true});
  expect(within(dialog).getByRole('button',{name:'Create project'})).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
  expect(ipc.createProject).not.toHaveBeenCalled();
  await user.click(trigger);
  expect(screen.getByRole('textbox',{name:'Project name'})).toHaveValue('Unfinished idea');
});

it('keeps a pending create bound to the open form and prevents duplicate submission', async()=>{
  let finish!:(value:typeof project)=>void;
  vi.mocked(ipc.createProject).mockImplementationOnce(()=>new Promise(resolve=>{finish=resolve;}));
  const user=userEvent.setup(); mount();
  await user.click(screen.getByRole('button',{name:'New Project'}));
  const dialog=screen.getByRole('dialog',{name:'New project'});
  await user.type(within(dialog).getByRole('textbox',{name:'Project name'}),'Field study');
  await user.click(within(dialog).getByRole('button',{name:'Create project'}));
  expect(within(dialog).getByRole('button',{name:'Creating…'})).toBeDisabled();
  await user.keyboard('{Escape}');
  expect(dialog).toBeInTheDocument();
  expect(ipc.createProject).toHaveBeenCalledTimes(1);
  finish(project);
  await waitFor(()=>expect(openProject).toHaveBeenCalledWith('created-project'));
});
