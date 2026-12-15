import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import { App } from '../App';
import * as ipc from '../api/ipc';

vi.mock('../api/ipc', async original => ({
  ...await original<typeof ipc>(), isTauri: false,
  getHomeState: vi.fn(async () => ({ projects: [], recent_items: [], loose_captures: [] })),
  getWorkspaceTree: vi.fn(async () => ({ projects: [], unassociated_pages: [] })),
  getSidebarItems: vi.fn(async () => ({ projects: [], notes: [], objects: [] })),
  getProviderCatalog: vi.fn(async () => []), listObjectTypes: vi.fn(async () => []),
  getObjectTypeCounts: vi.fn(async () => ({})), getObjectInstance: vi.fn(async () => null),
  createPage: vi.fn(), saveArtifact: vi.fn(), streamAdaptiveRun: vi.fn(),
  onScheduledTopicReady: vi.fn(async () => () => {}),
}));
vi.mock('../components/LeftSidebar', () => ({ LeftSidebar: ({ onNavigateHome, onNavigateAgent }: { onNavigateHome: () => void; onNavigateAgent: () => void }) =>
  <aside><button onClick={onNavigateHome}>QA Home</button><button onClick={onNavigateAgent}>QA Agent</button></aside>,
}));
vi.mock('../views/AgentView', () => ({ AgentView: () => <section>QA Agent screen</section> }));
vi.mock('../components/FocusView', () => ({ FocusView: () => <section>QA Saved capture</section> }));

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(ipc.getHomeState).mockResolvedValue({ projects: [], recent_items: [], loose_captures: [] });
  vi.mocked(ipc.getProviderCatalog).mockResolvedValue([]);
  vi.mocked(ipc.createPage).mockResolvedValue({ id: 'new-capture' } as never);
  vi.mocked(ipc.saveArtifact).mockResolvedValue({ id: 'new-capture' } as never);
});
const input = () => screen.getByRole('textbox', { name: 'Your thought or question' });
async function visitAgent(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole('button', { name: 'QA Agent' }));
  await screen.findByText('QA Agent screen');
}
async function visitHome(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole('button', { name: 'QA Home' }));
  await screen.findByRole('textbox', { name: 'Your thought or question' });
}

it('retains the exact unsent Capture draft through real App route unmounts without saving or AI calls', async () => {
  const user = userEvent.setup(); render(<App />);
  await user.type(await screen.findByRole('textbox', { name: 'Your thought or question' }), 'Unsent thought — keep my words.');
  await visitAgent(user); await visitHome(user);
  expect(input()).toHaveValue('Unsent thought — keep my words.');
  expect(screen.getByRole('button', { name: 'Workflow: Capture' })).toBeInTheDocument();
  expect(ipc.createPage).not.toHaveBeenCalled(); expect(ipc.saveArtifact).not.toHaveBeenCalled(); expect(ipc.streamAdaptiveRun).not.toHaveBeenCalled();
  await user.clear(input()); await visitAgent(user); await visitHome(user);
  expect(input()).toHaveValue('');
});

it('keeps a failed Capture draft across navigation and clears it on vault reset while Home is unmounted', async () => {
  const user = userEvent.setup(); vi.mocked(ipc.saveArtifact).mockRejectedValueOnce(new Error('QA save failed'));
  render(<App />); await user.type(await screen.findByRole('textbox', { name: 'Your thought or question' }), 'Keep after failed save');
  fireEvent.submit(screen.getByRole('form', { name: 'Capture or ask' }));
  await screen.findByText('Error: QA save failed');
  await visitAgent(user); await visitHome(user); expect(input()).toHaveValue('Keep after failed save');
  expect(ipc.createPage).toHaveBeenCalledTimes(1); expect(ipc.saveArtifact).toHaveBeenCalledTimes(1);
  await visitAgent(user); act(() => window.dispatchEvent(new Event('sthira:vault-reset')));
  await waitFor(() => expect(input()).toHaveValue(''));
  expect(ipc.saveArtifact).toHaveBeenCalledTimes(1);
});

it('clears the submitted draft before successful Capture navigates away, so it is not resurrected', async () => {
  const user = userEvent.setup(); render(<App />);
  await user.type(await screen.findByRole('textbox', { name: 'Your thought or question' }), 'Explicitly saved thought');
  fireEvent.submit(screen.getByRole('form', { name: 'Capture or ask' }));
  await screen.findByText('QA Saved capture'); await visitHome(user);
  expect(input()).toHaveValue(''); expect(ipc.createPage).toHaveBeenCalledTimes(1); expect(ipc.saveArtifact).toHaveBeenCalledTimes(1);
});

it('does not clear a newer draft when an older Capture save completes after navigation', async () => {
  let finish: (value: never) => void = () => {};
  vi.mocked(ipc.saveArtifact).mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
  const user = userEvent.setup(); render(<App />);
  await user.type(await screen.findByRole('textbox', { name: 'Your thought or question' }), 'First capture');
  fireEvent.submit(screen.getByRole('form', { name: 'Capture or ask' }));
  await waitFor(() => expect(ipc.saveArtifact).toHaveBeenCalledTimes(1));
  await visitAgent(user); await visitHome(user); await user.clear(input()); await user.type(input(), 'Newer unsent draft');
  await act(async () => finish({ id: 'new-capture' } as never));
  await visitHome(user); expect(input()).toHaveValue('Newer unsent draft');
  expect(ipc.createPage).toHaveBeenCalledTimes(1); expect(ipc.saveArtifact).toHaveBeenCalledTimes(1);
});


it('restores an AI draft with its explicit model and project source scope without submitting', async () => {
  const projects = [{ id: 'scoped-project', name: 'Scoped project', purpose: '', category: 'Research', item_count: 1, icon_type: 'folder', last_substantive_at: 0 }];
  vi.mocked(ipc.getHomeState).mockResolvedValue({ projects, recent_items: [], loose_captures: [] });
  vi.mocked(ipc.getProviderCatalog).mockResolvedValue([{ id: 'qa', display_name: 'QA provider', provider_type: 'ollama', base_url: 'http://127.0.0.1', has_api_key: false, is_enabled: true, models: [
    { id: 'default-model', provider_id: 'qa', model_identifier: 'default', display_name: 'Default model', is_enabled: true, is_default: true },
    { id: 'chosen-model', provider_id: 'qa', model_identifier: 'chosen', display_name: 'Chosen model', is_enabled: true, is_default: false },
  ] }] as never);
  const user = userEvent.setup(); render(<App />);
  await user.type(await screen.findByRole('textbox', { name: 'Your thought or question' }), 'Question for the scoped source');
  await user.click(screen.getByRole('button', { name: 'Workflow: Capture' }));
  await user.click(screen.getByRole('menuitemradio', { name: /^Ask/ }));
  await user.click(screen.getByRole('button', { name: /^Sources:/ }));
  await user.selectOptions(screen.getByRole('combobox', { name: 'Saved-page scope' }), 'scoped-project');
  await user.keyboard('{Escape}');
  await user.click(screen.getByTestId('home-model-selector'));
  await user.click(screen.getByRole('button', { name: /Chosen model/ }));
  await visitAgent(user); await visitHome(user);
  expect(input()).toHaveValue('Question for the scoped source');
  expect(screen.getByRole('button', { name: 'Workflow: Ask' })).toBeInTheDocument();
  await waitFor(() => expect(screen.getByTestId('home-model-selector')).toHaveAccessibleName('Choose model: Chosen model'));
  expect(screen.getByRole('button', { name: /^Sources: Scoped project/ })).toBeInTheDocument();
  const providers = await ipc.getProviderCatalog();
  await visitAgent(user);
  vi.mocked(ipc.getProviderCatalog).mockResolvedValue(providers.map(provider => ({ ...provider, models: provider.models.filter(model => model.id !== 'chosen-model') })));
  await visitHome(user);
  await waitFor(() => expect(screen.getByTestId('home-model-selector')).toHaveAccessibleName('Select a model'));
  expect(screen.getByRole('button', { name: 'Submit input' })).toBeDisabled();
  expect(screen.getByRole('button', { name: /^Sources: Scoped project/ })).toBeInTheDocument();
  expect(ipc.createPage).not.toHaveBeenCalled(); expect(ipc.streamAdaptiveRun).not.toHaveBeenCalled();
});
