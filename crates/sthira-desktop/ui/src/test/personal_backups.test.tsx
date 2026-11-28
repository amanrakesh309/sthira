import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { PersonalBackupsPanel } from '../components/PersonalBackupsPanel';
const api = vi.hoisted(() => ({ personalBackupInfo: vi.fn(), createPersonalBackup: vi.fn(), previewPersonalRestore: vi.fn(), restorePersonalBackup: vi.fn(), cancelPersonalRecovery: vi.fn(), discardPersonalRestore: vi.fn(), openRestoredVault: vi.fn() }));
vi.mock('../api/personalBackups', () => api);
vi.mock('../api/ipc', () => ({ isTauri: true }));
const preview = { ticketId: 'reviewed-ticket', destination: '/qa/recovery/Sthira restored abcdef12', expiresAtMs: 9999999999999, summary: { capturedAtMs: 1795872000000, checksumSha256: 'a'.repeat(64), counts: { artifacts: 8, projects: 2, artifact_revisions: 12 }, markdownFiles: 9, bytes: 1200 } };
beforeEach(() => {
  for (const fn of Object.values(api)) fn.mockReset();
  api.personalBackupInfo.mockResolvedValue({ vaultPath: '/qa/personal-vault', supported: true, maxBytes: 128 * 1024 * 1024 });
  api.createPersonalBackup.mockResolvedValue({ path: '/qa/personal.json', warning: null });
  api.previewPersonalRestore.mockResolvedValue(preview);
  api.restorePersonalBackup.mockResolvedValue({ path: preview.destination, warning: null });
  api.discardPersonalRestore.mockResolvedValue(undefined); api.openRestoredVault.mockResolvedValue(undefined); api.cancelPersonalRecovery.mockResolvedValue(true);
});
async function ready(beforeBackup?: () => Promise<boolean>) {
  const view = render(<PersonalBackupsPanel beforeBackup={beforeBackup} />);
  await waitFor(() => expect(screen.getByRole('button', { name: 'Create personal backup' })).toBeEnabled()); return view;
}
async function review() { fireEvent.click(screen.getByRole('button', { name: 'Choose backup to restore' })); await screen.findByRole('article', { name: 'Personal restore preview' }); }
describe('personal recovery with mocked native boundary', () => {
  it('flushes the editor before creating a backup and reports the exact saved destination', async () => {
    const save = vi.fn(async () => true); await ready(save); fireEvent.click(screen.getByRole('button', { name: 'Create personal backup' }));
    await screen.findByText(/Backup saved to \/qa\/personal.json/); expect(save).toHaveBeenCalledOnce(); expect(api.createPersonalBackup).toHaveBeenCalledOnce(); expect(save.mock.invocationCallOrder[0]).toBeLessThan(api.createPersonalBackup.mock.invocationCallOrder[0]);
  });
  it('blocks backup if the active editor cannot save and allows a retry', async () => {
    const save = vi.fn().mockResolvedValueOnce(false).mockResolvedValue(true); await ready(save); fireEvent.click(screen.getByRole('button', { name: 'Create personal backup' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('unsaved text is still in the editor'); expect(api.createPersonalBackup).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Create personal backup' })); await screen.findByText(/Backup saved/);
  });
  it('shows a destination preview and requires explicit confirmation before restoring the ticket', async () => {
    await ready(); await review(); expect(screen.getByText(preview.destination)).toBeInTheDocument();
    const restore = screen.getByRole('button', { name: 'Restore to new vault' }); expect(restore).toBeDisabled(); expect(api.restorePersonalBackup).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('checkbox', { name: /I trust this backup/ })); fireEvent.click(restore); await screen.findByRole('article', { name: 'Restored personal vault' });
    expect(api.restorePersonalBackup).toHaveBeenCalledWith('reviewed-ticket'); expect(api.openRestoredVault).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Open restored vault' })); await waitFor(() => expect(api.openRestoredVault).toHaveBeenCalledOnce());
  });
  it('retains the reviewed destination on failure and closes the ticket explicitly', async () => {
    api.restorePersonalBackup.mockRejectedValueOnce('The restore destination already exists'); await ready(); await review(); fireEvent.click(screen.getByRole('checkbox', { name: /I trust/ })); fireEvent.click(screen.getByRole('button', { name: 'Restore to new vault' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('already exists'); expect(screen.getByText(preview.destination)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Close preview' })); await waitFor(() => expect(screen.queryByRole('article', { name: 'Personal restore preview' })).not.toBeInTheDocument()); expect(api.discardPersonalRestore).toHaveBeenCalledOnce();
  });
  it('handles native picker cancellation and never creates a restore request', async () => {
    api.previewPersonalRestore.mockResolvedValue(null); api.createPersonalBackup.mockResolvedValue(null); await ready(); fireEvent.click(screen.getByRole('button', { name: 'Choose backup to restore' }));
    await screen.findByText(/Restore selection cancelled/); expect(api.restorePersonalBackup).not.toHaveBeenCalled(); fireEvent.click(screen.getByRole('button', { name: 'Create personal backup' })); await screen.findByText(/Backup cancelled. No file was created/);
  });
  it('requests cancellation while waiting and ignores late results after unmount', async () => {
    let complete!: (v: unknown) => void; api.createPersonalBackup.mockReturnValue(new Promise(resolve => { complete = resolve; }));
    const view = await ready(); fireEvent.click(screen.getByRole('button', { name: 'Create personal backup' })); fireEvent.click(await screen.findByRole('button', { name: 'Cancel recovery' }));
    await screen.findByText(/Cancellation requested/); expect(api.cancelPersonalRecovery).toHaveBeenCalledOnce(); view.unmount(); await act(async () => complete({ path: '/qa/late.json', warning: null })); expect(screen.queryByText(/late.json/)).not.toBeInTheDocument();
  });
});

it('recovers a completed background restore result after Settings is reopened', async () => {
  api.personalBackupInfo.mockResolvedValue({ vaultPath: '/qa/current', supported: true, maxBytes: 128, running: false, outcome: { kind: 'restore', path: preview.destination, warning: null, error: null } });
  await ready(); expect(await screen.findByRole('article', { name: 'Restored personal vault' })).toHaveTextContent(preview.destination);
  expect(screen.getByRole('button', { name: 'Open restored vault' })).toBeEnabled();
});
