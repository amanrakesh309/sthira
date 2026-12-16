import { afterEach, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { AccountDeviceSettings, HelpUpdatesSettings } from '../components/SettingsInformation';
import { WorkspaceGuide } from '../components/WorkspaceGuide';
import { helpArticles, getLinkedHelpArticle } from '../components/workspaceHelpArticles';

afterEach(() => vi.unstubAllEnvs());
it('explains the outcome guide and starts it only from an explicit Help action', () => {
  const start = vi.fn();
  render(<HelpUpdatesSettings onStartFirstUse={start} />);
  expect(screen.getByText(/choose saved project pages/i)).toBeInTheDocument();
  expect(start).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Create a case study or self-review' }));
  expect(start).toHaveBeenCalledOnce();
});
it('explains personal device limits without exposing beta sign-in, and opens backups explicitly', () => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
  const account = vi.fn(), backup = vi.fn();
  render(<AccountDeviceSettings onOpenAccount={account} onOpenBackups={backup} />);
  expect(screen.getByText('Personal automatic sync is not available.')).toBeInTheDocument();
  expect(screen.getByText(/does not connect Gmail/)).toBeInTheDocument();
  expect(screen.getByText(/Team sign-in and collaboration are deferred/)).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: /Manage Google/ })).not.toBeInTheDocument();
  expect(account).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Open backup & restore' }));
  expect(backup).toHaveBeenCalledOnce();
});
it('shows a real development session and requires an explicit account-management action', () => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '');
  const account = vi.fn();
  render(<AccountDeviceSettings onOpenBackups={vi.fn()} onOpenAccount={account}
    session={{ status: 'signedIn', email: 'qa@example.test', currentSessionId: 'qa-session', currentDeviceLabel: 'QA device', devices: [] }} />);
  expect(screen.getByText('qa@example.test')).toBeInTheDocument();
  expect(account).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Manage Google account & sessions' }));
  expect(account).toHaveBeenCalledOnce();
});
it('routes documentation and changelog to bundled Help articles', () => {
  const help = vi.fn();
  render(<HelpUpdatesSettings onOpenHelp={help} />);
  fireEvent.click(screen.getByRole('button', { name: 'Read user guide' }));
  expect(help).toHaveBeenLastCalledWith('documentation');
  fireEvent.click(screen.getByRole('button', { name: 'Open changelog' }));
  expect(help).toHaveBeenLastCalledWith('changelog');
  expect(getLinkedHelpArticle('../CHANGELOG.md')).toBe('changelog');
  expect(getLinkedHelpArticle('docs/user-guide.md')).toBe('documentation');
});
it('renders and searches offline device documentation in beta Help', () => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
  render(<WorkspaceGuide entry="help" onClose={vi.fn()} />);
  fireEvent.change(screen.getByRole('textbox', { name: 'Search help topics' }), { target: { value: 'automatic sync' } });
  fireEvent.click(screen.getByRole('button', { name: 'Accounts and devices' }));
  expect(screen.getByText(/Personal automatic sync is not available/)).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Back to Help' })).toBeInTheDocument();
  expect(helpArticles.changelog.markdown).toContain('Linux tester prerelease');
  expect(helpArticles.changelog.markdown).toContain('https://github.com/amanrakesh309/sthira/releases/tag/v0.1.0-beta.1-linux');
});

it('keeps beta Help free of unverified AI generation entry points', () => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
  render(<HelpUpdatesSettings onStartFirstUse={vi.fn()} />);
  expect(screen.queryByRole('button', { name: 'Create a case study or self-review' })).not.toBeInTheDocument();
});
