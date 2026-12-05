import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { UniversalInputBar } from '../components/UniversalInputBar';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class { onmessage = () => {}; } }));
const providers = [{ id: 'local', display_name: 'Ollama', provider_type: 'ollama', base_url: 'http://127.0.0.1:11434', has_api_key: false, is_enabled: true, models: [
  { id: 'local-model', provider_id: 'local', model_identifier: 'qa', display_name: 'Local QA model', is_enabled: true, is_default: true, context_window: 8192, supports_structured_output: true, web_search_capability: 'engine_augmented_only' },
] }];
const projects = [{ id: 'launch', name: 'Launch', purpose: '', category: 'Research', item_count: 1, icon_type: 'brain', last_substantive_at: 0 }];
const answer = { model_name: 'Local QA model', claims: [{ text: 'Launch is Friday.', quote: 'The launch is Friday.', source_index: 1 }], sources: [{ artifact_id: 'source', title: 'Launch decision', version: 3, content_hash: 'hash', excerpt: 'The launch is Friday.' }], insufficient_evidence: false };
beforeEach(() => {
  invoke.mockReset().mockImplementation(async (command: string) => {
    if (command === 'cmd_get_provider_catalog') return providers;
    if (command === 'cmd_ask_workspace') return answer;
    if (command === 'cmd_create_page') return { id: 'capture' };
    return null;
  });
});
afterEach(() => vi.unstubAllEnvs());
async function chooseWorkflow(user: ReturnType<typeof userEvent.setup>, label: string) {
  await user.click(screen.getByRole('button', { name: /^Workflow:/ }));
  await user.click(screen.getByRole('menuitemradio', { name: new RegExp(`^${label}`) }));
}

it('defaults to model-free Capture and changes workflow without submitting or losing the draft', async () => {
  const user = userEvent.setup();
  render(<UniversalInputBar />);
  expect(screen.getByRole('button', { name: 'Workflow: Capture' })).toBeInTheDocument();
  expect(screen.queryByTestId('home-model-selector')).not.toBeInTheDocument();
  expect(screen.queryByRole('button', { name: /^Sources:/ })).not.toBeInTheDocument();
  await user.type(screen.getByRole('textbox'), 'Keep my thought');
  await chooseWorkflow(user, 'Research');
  expect(screen.getByRole('textbox')).toHaveValue('Keep my thought');
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_create_page' || command === 'cmd_ask_workspace')).toBe(false);
});

it('asks selected saved-page scope only on submit and opens the exact cited page', async () => {
  const user = userEvent.setup(), open = vi.fn();
  render(<UniversalInputBar projects={projects} onOpenArtifact={open} />);
  await chooseWorkflow(user, 'Ask');
  await user.click(screen.getByRole('button', { name: /^Sources:/ }));
  await user.selectOptions(screen.getByRole('combobox', { name: 'Saved-page scope' }), 'launch');
  await user.keyboard('{Escape}');
  expect(screen.getByRole('button', { name: /^Sources: Launch.*Web off/ })).toHaveFocus();
  await user.type(screen.getByRole('textbox'), 'When is the launch?');
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_ask_workspace')).toBe(false);
  await user.click(screen.getByRole('button', { name: 'Submit input' }));
  expect(await screen.findByText('Launch is Friday.')).toBeVisible();
  expect(invoke).toHaveBeenCalledWith('cmd_ask_workspace', expect.objectContaining({ question: 'When is the launch?', modelId: 'local-model', projectId: 'launch', requestId: expect.stringMatching(/^workspace-answer:/) }));
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_create_page')).toBe(false);
  await user.click(screen.getByRole('button', { name: /Launch decision.*version 3/ }));
  expect(open).toHaveBeenCalledWith('source', null);
});

it('stops an answer and ignores a late response while retaining the question', async () => {
  let resolve!: (value: unknown) => void;
  const original = invoke.getMockImplementation()!;
  invoke.mockImplementation((command, args) => command === 'cmd_ask_workspace' ? new Promise(r => { resolve = r; }) : original(command, args));
  const user = userEvent.setup();
  render(<UniversalInputBar />);
  await chooseWorkflow(user, 'Ask');
  await user.type(screen.getByRole('textbox'), 'Keep this question');
  await user.click(screen.getByRole('button', { name: 'Submit input' }));
  await user.click(screen.getByRole('button', { name: 'Stop answering' }));
  await act(async () => { resolve(answer); });
  expect(screen.queryByText('Launch is Friday.')).not.toBeInTheDocument();
  expect(screen.getByRole('textbox')).toHaveValue('Keep this question');
  expect(invoke).toHaveBeenCalledWith('cmd_cancel_request', expect.objectContaining({ requestId: expect.stringMatching(/^workspace-answer:/) }));
});

it('keeps Research web access off until granted and forwards the chosen saved-page scope', async () => {
  const user = userEvent.setup(), research = vi.fn().mockResolvedValue({});
  render(<UniversalInputBar projects={projects} onStartResearch={research} />);
  await chooseWorkflow(user, 'Research');
  await user.click(screen.getByRole('button', { name: /^Sources:/ }));
  expect(screen.getByRole('checkbox', { name: 'Web access' })).not.toBeChecked();
  await user.selectOptions(screen.getByRole('combobox', { name: 'Saved-page scope' }), 'launch');
  await user.keyboard('{Escape}');
  await user.type(screen.getByRole('textbox'), 'Investigate the launch');
  await user.click(screen.getByRole('button', { name: 'Submit input' }));
  await waitFor(() => expect(research).toHaveBeenCalledWith('Investigate the launch', 'local_vault_only', null, null, 'local-model', 'launch'));
});

it('excludes Ask and AI controls from public beta even when an Ask draft was restored', async () => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
  render(<UniversalInputBar initialMode={'ask' as never} initialInputVal="Keep this draft" />);
  expect(screen.getByRole('textbox')).toHaveValue('Keep this draft');
  expect(screen.queryByRole('button', { name: /^Workflow:/ })).not.toBeInTheDocument();
  expect(screen.queryByTestId('home-model-selector')).not.toBeInTheDocument();
  expect(screen.queryByRole('button', { name: /^Sources:/ })).not.toBeInTheDocument();
});

it('requires a new explicit scope when a selected source project disappears', async () => {
  const user = userEvent.setup();
  const view = render(<UniversalInputBar projects={projects} />);
  await chooseWorkflow(user, 'Ask');
  await user.click(screen.getByRole('button', { name: /^Sources:/ }));
  await user.selectOptions(screen.getByRole('combobox', { name: 'Saved-page scope' }), 'launch');
  await user.keyboard('{Escape}');
  await user.type(screen.getByRole('textbox'), 'Keep my scoped question');
  view.rerender(<UniversalInputBar projects={[]} />);
  expect(screen.getByRole('button', { name: 'Submit input' })).toBeDisabled();
  expect(screen.getByRole('textbox')).toHaveValue('Keep my scoped question');
  expect(screen.getByText(/selected source project is unavailable/)).toBeVisible();
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_ask_workspace')).toBe(false);
});

it('uses the web only after an explicit Research grant', async () => {
  const user = userEvent.setup(), research = vi.fn().mockResolvedValue({});
  render(<UniversalInputBar onStartResearch={research} />);
  await chooseWorkflow(user, 'Research');
  await user.click(screen.getByRole('button', { name: /^Sources:/ }));
  await user.click(screen.getByRole('checkbox', { name: 'Web access' }));
  await user.keyboard('{Escape}');
  expect(screen.getByRole('button', { name: /^Sources:.*Web on/ })).toBeInTheDocument();
  expect(research).not.toHaveBeenCalled();
  await user.type(screen.getByRole('textbox'), 'Investigate the launch');
  await user.click(screen.getByRole('button', { name: 'Submit input' }));
  await waitFor(() => expect(research).toHaveBeenCalledWith('Investigate the launch', 'always_search', null, null, 'local-model', null));
});

it('explains prompt-only workflows and dismisses their informational Sources menu with Escape', async () => {
  const user = userEvent.setup();
  render(<UniversalInputBar />);
  await chooseWorkflow(user, 'Plan');
  const trigger = screen.getByRole('button', { name: /^Sources:/ });
  await user.click(trigger);
  expect(screen.getByText(/Plan uses your prompt only/)).toBeVisible();
  expect(screen.queryByRole('combobox', { name: 'Saved-page scope' })).not.toBeInTheDocument();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('dialog', { name: 'Sources' })).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
});

it('dismisses a composer menu when another surface takes keyboard focus', async () => {
  const user = userEvent.setup();
  render(<><button type="button">Another surface</button><UniversalInputBar /></>);
  await chooseWorkflow(user, 'Ask');
  await user.click(screen.getByRole('button', { name: /^Sources:/ }));
  expect(screen.getByRole('dialog', { name: 'Sources' })).toBeInTheDocument();
  act(() => screen.getByRole('button', { name: 'Another surface' }).focus());
  expect(screen.queryByRole('dialog', { name: 'Sources' })).not.toBeInTheDocument();
});
