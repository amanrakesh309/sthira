import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import { ModelSettingsModal } from '../components/ModelSettingsModal';
import { defaultHomeLayout } from '../api/homeLayout';
const mocks = vi.hoisted(() => ({ get: vi.fn(), save: vi.fn() }));
vi.mock('../api/homeLayout', async original => ({ ...await original<typeof import('../api/homeLayout')>(), getHomeLayout: mocks.get, saveHomeLayout: mocks.save }));
vi.mock('../api/connections', () => ({ searchConnectionTargets: vi.fn(async () => []) }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async (command: string) => ['cmd_get_provider_catalog', 'cmd_list_object_types', 'cmd_get_object_type_counts'].includes(command) ? [] : null) }));
beforeEach(() => {
  vi.clearAllMocks();
  mocks.get.mockResolvedValue({ vault_id: 'settings-qa', state: { revision: 0, layout: defaultHomeLayout() }, blocks: [] });
});
it('keeps dirty layout changes in Settings through close, Escape and section navigation', async () => {
  const user = userEvent.setup(), close = vi.fn();
  render(<ModelSettingsModal isOpen initialTab="home" onClose={close} onVaultMutated={vi.fn()} />);
  const title = await screen.findByRole('textbox', { name: 'Home title' });
  await user.clear(title); await user.type(title, 'Keep these unsaved changes');
  await user.click(screen.getByRole('button', { name: 'Close Settings' }));
  await screen.findByText(/Save or cancel your Home layout changes/);
  expect(close).not.toHaveBeenCalled();
  fireEvent.keyDown(document, { key: 'Escape' });
  await user.click(screen.getByRole('button', { name: 'Appearance' }));
  expect(title).toHaveValue('Keep these unsaved changes');
  expect(screen.getByRole('button', { name: 'Home layout' })).toHaveAttribute('aria-current', 'page');
  await user.click(screen.getByRole('button', { name: 'Cancel' }));
  await user.click(screen.getByRole('button', { name: 'Appearance' }));
  await waitFor(() => expect(screen.getByRole('button', { name: 'Appearance' })).toHaveAttribute('aria-current', 'page'));
  expect(mocks.save).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', { name: 'Close Settings' }));
  await waitFor(() => expect(close).toHaveBeenCalledOnce());
});

it('dismisses the nested Home picker with Escape without closing Settings', async () => {
  const user = userEvent.setup(), close = vi.fn();
  render(<ModelSettingsModal isOpen initialTab="home" onClose={close} onVaultMutated={vi.fn()} />);
  await screen.findByRole('textbox', { name: 'Home title' });
  await user.click(screen.getByRole('button', { name: 'Add section' }));
  const dialogs = screen.getAllByRole('dialog');
  expect(dialogs).toHaveLength(2);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.getAllByRole('dialog')).toHaveLength(1));
  expect(close).not.toHaveBeenCalled();
  expect(screen.getByRole('textbox', { name: 'Home title' })).toBeVisible();
});

it('disables block moves across a hidden-row boundary instead of offering a no-op', async () => {
  const layout=defaultHomeLayout();layout.rows[1].hidden=true;
  mocks.get.mockResolvedValue({vault_id:'settings-qa',state:{revision:0,layout},blocks:[]});
  render(<ModelSettingsModal isOpen initialTab="home" onClose={vi.fn()} onVaultMutated={vi.fn()}/>);
  await screen.findByRole('textbox',{name:'Home title'});
  expect(screen.getByRole('button',{name:'Move Capture down'})).toBeDisabled();
  expect(screen.getByRole('button',{name:'Move row 1 down'})).toBeEnabled();
});

it('exposes the current dirty Settings guard to native quit requests', async () => {
  let guard:(()=>Promise<boolean>)|null=null;
  const user=userEvent.setup();
  render(<ModelSettingsModal isOpen initialTab="home" onClose={vi.fn()} onVaultMutated={vi.fn()} registerBeforeLeave={value=>{guard=value;}}/>);
  const title=await screen.findByRole('textbox',{name:'Home title'});
  await user.type(title,' unsaved');
  expect(guard).not.toBeNull();
  const allowed=await (guard as unknown as ()=>Promise<boolean>)();
  expect(allowed).toBe(false);
  await user.click(screen.getByRole('button',{name:'Cancel'}));
  expect(await (guard as unknown as ()=>Promise<boolean>)()).toBe(true);
});
