import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { ModelSettingsModal } from '../components/ModelSettingsModal';
import type { SearchProviderEntry } from '../types/sthira';
const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
let rows: SearchProviderEntry[];
let rejectSave = false;
const settings = () => render(<ModelSettingsModal isOpen onClose={() => {}} onVaultMutated={() => {}} initialTab="search" />);
const row = (name: string) => screen.getByRole('region', { name: `${name} search provider` });
beforeEach(() => {
  rejectSave = false;
  rows = [{ id: 'searxng', display_name: 'My search', provider_type: 'searxng', endpoint_url: 'http://localhost:8080', is_enabled: true, is_default: true }];
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args?: any) => {
    if (command === 'cmd_get_provider_catalog') return [];
    if (command === 'cmd_get_search_providers') return rows.map(x => ({ ...x }));
    if (command === 'cmd_add_search_provider_preset') {
      const id = args.presetId ?? args.preset_id;
      let entry = rows.find(x => x.id === id);
      if (!entry) {
        entry = id === 'keenable'
          ? { id, display_name: 'Keenable', provider_type: 'keenable_public', endpoint_url: 'https://api.keenable.ai/v1/search/public', is_enabled: false, is_default: false }
          : { id, display_name: 'Ollama Search', provider_type: 'ollama_search', endpoint_url: 'https://ollama.com/api/web_search', is_enabled: false, is_default: false };
        rows.push(entry);
      }
      return { ...entry };
    }
    if (command === 'cmd_save_search_provider') {
      if (rejectSave) throw new Error('Secure storage unavailable');
      rows = rows.map(x => x.id === args.entry.id ? { ...args.entry, api_key: null, has_api_key: !!args.entry.api_key || x.has_api_key } : { ...x, is_default: args.entry.is_default ? false : x.is_default });
      return;
    }
    if (command === 'cmd_test_search_provider') return [];
    return null;
  });
});
describe('explicit search provider presets', () => {
  it('adds disabled keyless search while preserving primary and unsaved setup', async () => {
    settings();
    const original = await screen.findByDisplayValue('http://localhost:8080');
    fireEvent.change(original, { target: { value: 'http://localhost:9090/owner-draft' } });
    fireEvent.change(screen.getByLabelText('Provider preset'), { target: { value: 'keenable' } });
    expect(screen.getByText(/Search queries go to Keenable/)).toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Add provider' }));
    const added = await screen.findByRole('region', { name: 'Keenable search provider' });
    expect(within(added).getByRole('button', { name: 'Disabled' })).toBeVisible();
    expect(within(added).getByRole('button', { name: 'Test Search' })).toBeDisabled();
    expect(within(added).queryByLabelText(/API Key/)).not.toBeInTheDocument();
    expect(original).toHaveValue('http://localhost:9090/owner-draft');
    expect(within(row('My search')).getByText('Primary')).toBeVisible();
    expect(rows.filter(x => x.is_default).map(x => x.id)).toEqual(['searxng']);
    expect(rows.find(x => x.id === 'keenable')).toMatchObject({ is_enabled: false, is_default: false });
  });
  it('reuses an existing preset without overwriting owner configuration', async () => {
    rows.push({ id: 'keenable', display_name: 'My Keenable', provider_type: 'keenable_public', endpoint_url: 'https://api.keenable.ai/v1/search/public', is_enabled: true, is_default: false });
    settings();
    await screen.findByRole('region', { name: 'My Keenable search provider' });
    fireEvent.click(screen.getByRole('button', { name: 'Add provider' }));
    await screen.findByText(/Already added/);
    expect(screen.getAllByRole('region', { name: 'My Keenable search provider' })).toHaveLength(1);
    expect(rows.find(x => x.id === 'keenable')).toMatchObject({ display_name: 'My Keenable', is_enabled: true, is_default: false });
  });
  it('discloses hosted Ollama and retains a replacement key on failed save', async () => {
    settings();
    await screen.findByDisplayValue('http://localhost:8080');
    fireEvent.change(screen.getByLabelText('Provider preset'), { target: { value: 'ollama-search' } });
    expect(screen.getByText(/including when your selected model runs locally/)).toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Add provider' }));
    const added = await screen.findByRole('region', { name: 'Ollama Search search provider' });
    const key = within(added).getByLabelText('API Key (Required)');
    expect(within(added).getByLabelText('Endpoint URL')).toHaveAttribute('readonly');
    fireEvent.change(key, { target: { value: 'synthetic-isolated-key' } });
    rejectSave = true;
    fireEvent.click(within(added).getByRole('button', { name: 'Save Settings' }));
    await screen.findByText(/Secure storage unavailable/);
    expect(key).toHaveValue('synthetic-isolated-key');
    expect(within(row('My search')).getByText('Primary')).toBeVisible();
  });
  it('labels saved-settings testing and preserves query and URL drafts after update', async () => {
    settings();
    const endpoint = await screen.findByDisplayValue('http://localhost:8080');
    const query = within(row('My search')).getByLabelText(/^Test query/);
    fireEvent.change(endpoint, { target: { value: 'http://localhost:9090/newer-edit' } });
    fireEvent.change(query, { target: { value: 'My pending search query' } });
    expect(within(row('My search')).getByText(/Test Search uses saved settings/)).toBeVisible();
    fireEvent.click(within(row('My search')).getByRole('button', { name: 'Enabled' }));
    await waitFor(() => expect(within(row('My search')).getByRole('button', { name: 'Disabled' })).toBeVisible());
    expect(endpoint).toHaveValue('http://localhost:9090/newer-edit');
    expect(query).toHaveValue('My pending search query');
  });
});

it('keeps a newer enabled state when a stale Add-existing response arrives later', async () => {
  const existing: SearchProviderEntry = { id: 'keenable', display_name: 'My Keenable', provider_type: 'keenable_public', endpoint_url: 'https://api.keenable.ai/v1/search/public', is_enabled: false, is_default: false };
  rows.push(existing);
  let finish: (entry: SearchProviderEntry) => void = () => {};
  const pending = new Promise<SearchProviderEntry>(resolve => { finish = resolve; });
  const original = invoke.getMockImplementation()!;
  invoke.mockImplementation((command: string, args?: any) => command === 'cmd_add_search_provider_preset' ? pending : original(command, args));
  settings();
  await screen.findByRole('region', { name: 'My Keenable search provider' });
  fireEvent.click(screen.getByRole('button', { name: 'Add provider' }));
  fireEvent.click(within(row('My Keenable')).getByRole('button', { name: 'Disabled' }));
  await waitFor(() => expect(within(row('My Keenable')).getByRole('button', { name: 'Enabled' })).toBeVisible());
  await act(async () => { finish({ ...existing }); await pending; });
  expect(within(row('My Keenable')).getByRole('button', { name: 'Enabled' })).toBeVisible();
  fireEvent.click(within(row('My Keenable')).getByRole('button', { name: 'Save Settings' }));
  await waitFor(() => expect(rows.find(entry => entry.id === 'keenable')?.is_enabled).toBe(true));
});
