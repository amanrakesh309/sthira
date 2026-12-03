import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import { ToolConnectionsSettings } from '../components/ToolConnectionsSettings';
const mocks = vi.hoisted(() => ({ list:vi.fn(), discover:vi.fn(), connect:vi.fn(), revoke:vi.fn() }));
vi.mock('../api/externalTools', () => ({ listExternalTools:mocks.list, discoverExternalTools:mocks.discover, connectExternalTools:mocks.connect, revokeExternalTools:mocks.revoke }));
beforeEach(() => { vi.clearAllMocks(); mocks.list.mockResolvedValue([]); mocks.discover.mockResolvedValue([{name:'echo',description:'A QA echo tool',inputSchema:{type:'object'}}]); mocks.connect.mockResolvedValue({id:'qa'}); });
it('discovers only on explicit request and saves only selected tools', async () => {
  const user = userEvent.setup(); render(<ToolConnectionsSettings />);
  await screen.findByRole('button', { name:'Discover tools' });
  expect(mocks.discover).not.toHaveBeenCalled();
  await user.type(screen.getByRole('textbox', {name:'Connection name'}), 'QA tools');
  await user.type(screen.getByRole('textbox', {name:'Server executable'}), '/usr/bin/python3');
  await user.click(screen.getByRole('button', {name:'Discover tools'}));
  const tool = await screen.findByRole('checkbox', {name:/echo/});
  expect(tool).not.toBeChecked();
  await user.click(tool);
  await user.click(screen.getByRole('button', {name:'Connect selected tools'}));
  await waitFor(() => expect(mocks.connect).toHaveBeenCalledWith(expect.objectContaining({name:'QA tools',selected_tools:['echo']})));
});
it('clears stale discovery when the executable or arguments change', async () => {
  const user=userEvent.setup();render(<ToolConnectionsSettings />);
  await user.type(screen.getByRole('textbox',{name:'Server executable'}),'/usr/bin/python3');
  await user.click(screen.getByRole('button',{name:'Discover tools'}));
  await screen.findByRole('checkbox',{name:/echo/});
  await user.type(screen.getByRole('textbox',{name:'Server arguments as JSON'}),' ');
  expect(screen.queryByRole('checkbox',{name:/echo/})).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Connect selected tools'})).not.toBeInTheDocument();
});

it('reviews a named external call and its arguments before execution', async () => {
  const { AgentWorkflowReview } = await import('../components/AgentWorkflowReview');
  const user = userEvent.setup(), apply = vi.fn();
  const step = {id:'tool-step',sequence:1,state:'pending',artifact_id:null,turn_id:null,change_set_id:null,basis_content_md:null,action:{type:'propose_external_tool',connection_id:'qa',tool_name:'echo',arguments:{text:'Synthetic content'},reason:'Check the QA server'},result:{connection_name:'QA tools',launch:{command:'/usr/bin/python3',args:['qa.py']}}};
  const run = {id:'run',model_name:'QA model',provider_name:'Local QA',project_id:null};
  render(<AgentWorkflowReview run={run as import('../api/workspaceAgent').AgentRun} step={step as import('../api/workspaceAgent').AgentStep} current="" stale={false} pending={false} error={null} onClose={vi.fn()} onApply={apply} onDismiss={vi.fn()} onOpenArtifact={vi.fn()} />);
  expect(screen.getByText(/Synthetic content/)).toBeVisible();
  expect(apply).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button',{name:'Run tool once'}));
  expect(apply).toHaveBeenCalledOnce();
});

it('drops an old-vault discovery result and clears its setup on reset', async () => {
  const { act } = await import('@testing-library/react');
  let resolve!:(value:unknown)=>void;
  mocks.discover.mockReturnValue(new Promise(r=>{resolve=r;}));
  const user=userEvent.setup();render(<ToolConnectionsSettings/>);
  await user.type(screen.getByRole('textbox',{name:'Server executable'}),'/usr/bin/python3');
  await user.click(screen.getByRole('button',{name:'Discover tools'}));
  act(()=>{window.dispatchEvent(new Event('sthira:vault-reset'));});
  await act(async()=>{resolve([{name:'old-vault-tool',description:'stale',inputSchema:{type:'object'}}]);});
  expect(screen.getByRole('textbox',{name:'Server executable'})).toHaveValue('');
  expect(screen.queryByRole('checkbox',{name:/old-vault-tool/})).not.toBeInTheDocument();
});
