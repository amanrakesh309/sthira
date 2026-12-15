import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ModelSettingsModal } from '../components/ModelSettingsModal';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
const provider = {
  id: 'brave', display_name: 'Brave Search API', provider_type: 'brave',
  endpoint_url: 'https://api.search.brave.com/res/v1/web/search',
  has_api_key: true, is_enabled: true, is_default: true,
};
const props = { isOpen: true, onClose: vi.fn(), onVaultMutated: vi.fn() };
const success = { message: null, migrationRequired: false, cleanupPending: false };
async function searchSettings() {
  const view = render(<ModelSettingsModal {...props} />);
  fireEvent.click(screen.getByRole('button', { name: /^Search$/ }));
  await screen.findByPlaceholderText('Saved key — enter a replacement');
  return view;
}
beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === 'cmd_local_search_status') return {saved_items:0,indexed_items:0,stale_entries:0};
    if (cmd === 'cmd_get_search_providers') return [provider];
    if (cmd === 'cmd_get_provider_catalog') return [];
    if (cmd === 'cmd_get_credential_storage_status') return success;
    return null;
  });
});

describe('secure credential Settings boundaries (mocked IPC)', () => {
  it('shows presence without loading a saved secret and preserves it on a blank save', async () => {
    await searchSettings();
    const input = screen.getByPlaceholderText('Saved key — enter a replacement');
    expect(input).toHaveValue('');
    expect(input).toHaveAttribute('type', 'password');
    fireEvent.click(screen.getByRole('button', { name: 'Show Brave Search API API key' }));
    expect(input).toHaveValue('');
    expect(screen.getByText(/Leaving this field blank keeps it/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Save Settings' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('cmd_save_search_provider', {
      entry: { ...provider, api_key: null },
    }));
  });

  it('keeps a typed replacement after failed save and clears it after a successful retry', async () => {
    await searchSettings();
    const input = screen.getByPlaceholderText('Saved key — enter a replacement');
    const original = invoke.getMockImplementation()!;
    let fail = true;
    invoke.mockImplementation(async (...args) => {
      if (args[0] === 'cmd_save_search_provider' && fail) throw 'Secure credential storage is locked';
      return original(...args);
    });
    fireEvent.change(input, { target: { value: 'synthetic-replacement' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Settings' }));
    await screen.findByText(/Failed to save provider settings: Secure credential storage is locked/);
    expect(input).toHaveValue('synthetic-replacement');
    fail = false;
    fireEvent.click(screen.getByRole('button', { name: 'Save Settings' }));
    await waitFor(() => expect(input).toHaveValue(''));
    expect(input).toHaveAttribute('type', 'password');
  });

  it('retains a newer replacement typed while an earlier save is pending and clears drafts on close', async () => {
    let complete!: () => void;
    const pending = new Promise<void>(resolve => { complete = resolve; });
    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation((...args) => args[0] === 'cmd_save_search_provider' ? pending : original(...args));
    const view = await searchSettings();
    const input = screen.getByPlaceholderText('Saved key — enter a replacement');
    fireEvent.change(input, { target: { value: 'submitted-key' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Settings' }));
    fireEvent.change(input, { target: { value: 'newer-key' } });
    await act(async () => complete());
    expect(input).toHaveValue('newer-key');
    view.rerender(<ModelSettingsModal {...props} isOpen={false} />);
    view.rerender(<ModelSettingsModal {...props} />);
    fireEvent.click(screen.getByRole('button', { name: /^Search$/ }));
    await waitFor(() => expect(screen.getByPlaceholderText('Saved key — enter a replacement')).toHaveValue(''));
  });

  it('shows failed migration and retries it before refreshing redacted settings', async () => {
    let locked = true;
    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation((...args) => args[0] === 'cmd_get_credential_storage_status'
      ? Promise.resolve(locked ? { message: 'Unlock credential storage. Existing keys were kept.', migrationRequired: true, cleanupPending: false } : success)
      : original(...args));
    await searchSettings();
    expect(await screen.findByRole('alert')).toHaveTextContent('Existing keys were kept');
    locked = false;
    fireEvent.click(screen.getByRole('button', { name: 'Retry credential migration' }));
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument());
    expect(invoke.mock.calls.filter(c => c[0] === 'cmd_get_search_providers').length).toBeGreaterThanOrEqual(2);
  });
});
