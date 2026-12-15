import {act, render, screen} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {useEffect, useRef} from 'react';
import {App} from '../App';
import {UniversalInputBar} from '../components/UniversalInputBar';
import type {HomeComposerDraft} from '../components/HomeView';
import type {ApplicationMenuAction} from '../hooks/useApplicationMenu';
import * as ipc from '../api/ipc';
const menu = vi.hoisted(() => ({action: (_action: ApplicationMenuAction) => {}}));
vi.mock('../hooks/useApplicationMenu', () => ({useApplicationMenu: (callback: (action: ApplicationMenuAction) => void) => {menu.action = callback;}}));
vi.mock('../api/ipc', async original => ({
  ...await original<typeof ipc>(), isTauri: false,
  getHomeState: vi.fn(async () => ({projects: [], recent_items: [], loose_captures: []})),
  getWorkspaceTree: vi.fn(async () => ({projects: [], unassociated_pages: []})),
  getSidebarItems: vi.fn(async () => ({projects: [], notes: [], objects: []})),
  getProviderCatalog: vi.fn(async () => []), listObjectTypes: vi.fn(async () => []),
  getObjectTypeCounts: vi.fn(async () => ({})), getObjectInstance: vi.fn(async () => null),
  getSearchProviders: vi.fn(async () => []),
  createPage: vi.fn(), saveArtifact: vi.fn(), streamAdaptiveRun: vi.fn(),
  onScheduledTopicReady: vi.fn(async () => () => {}),
}));
vi.mock('../components/LeftSidebar', () => ({LeftSidebar: ({onOpenSettings, onNavigateAgent}: {onOpenSettings: () => void; onNavigateAgent: () => void}) =>
  <aside><button onClick={onOpenSettings}>Sidebar Settings</button><button onClick={onNavigateAgent}>Visit Agent</button></aside>,
}));
// This fixture isolates App's guard-registration contract. The composer and Settings remain real.
// Actual speech lifecycle and Home's guard are covered by home_dictation.test.tsx.
vi.mock('../components/HomeView', () => ({HomeView: function HomeGuardFixture({registerBeforeLeave, composerDraftRef, onOpenSettings}: {registerBeforeLeave: (guard: (() => Promise<boolean>) | null) => void; composerDraftRef: {current: HomeComposerDraft}; onOpenSettings: () => void}) {
  const active = useRef(false);
  useEffect(() => {registerBeforeLeave(async () => !active.current); return () => registerBeforeLeave(null);}, [registerBeforeLeave]);
  return <><UniversalInputBar initialInputVal={composerDraftRef.current.text} onDraftChange={(text, mode) => {composerDraftRef.current = {text, mode};}}/><button onClick={() => {active.current = true;}}>Begin protected Home work</button><button onClick={() => {active.current = false;}}>Finish protected Home work</button><button onClick={onOpenSettings}>Home model settings</button></>;
}}));
vi.mock('../views/AgentView', () => ({AgentView: function AgentGuardFixture({registerBeforeLeave}: {registerBeforeLeave: (guard: (() => Promise<boolean>) | null) => void}) {
  useEffect(() => {registerBeforeLeave(async () => false); return () => registerBeforeLeave(null);}, [registerBeforeLeave]);
  return <section>Agent screen</section>;
}}));
beforeEach(() => {vi.clearAllMocks(); vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', ''); vi.stubEnv('VITE_DEV_FLOATING_DICTATION', '');});
afterEach(() => vi.unstubAllEnvs());
const settings = () => screen.queryByRole('dialog', {name: 'Settings'});
async function enterDraftAndProtect(user: ReturnType<typeof userEvent.setup>) {
  await user.type(await screen.findByRole('textbox', {name: 'Your thought or question'}), 'Keep this unsent Home draft.');
  await user.click(screen.getByRole('button', {name: 'Begin protected Home work'}));
}
async function openEntry(user: ReturnType<typeof userEvent.setup>, entry: string) {
  if (entry === 'sidebar') await user.click(screen.getByRole('button', {name: 'Sidebar Settings'}));
  else if (entry === 'Home') await user.click(screen.getByRole('button', {name: 'Home model settings'}));
  else if (entry === 'global event') await act(async () => {window.dispatchEvent(new CustomEvent('sthira:open-settings', {detail: 'home'}));});
  else await act(async () => menu.action('settings'));
}
it.each(['sidebar', 'Home', 'global event', 'native menu'])('keeps %s Settings closed until protected Home work finishes', async entry => {
  const user = userEvent.setup(); render(<App/>); await enterDraftAndProtect(user);
  await openEntry(user, entry);
  expect(settings()).not.toBeInTheDocument();
  expect(screen.getByRole('textbox', {name: 'Your thought or question'})).toHaveValue('Keep this unsent Home draft.');
  await user.click(screen.getByRole('button', {name: 'Finish protected Home work'}));
  await openEntry(user, entry);
  expect(await screen.findByRole('dialog', {name: 'Settings'})).toBeVisible();
  expect(screen.getByLabelText('Your thought or question')).toHaveValue('Keep this unsent Home draft.');
  await user.click(screen.getByRole('button', {name: 'Close Settings'}));
  expect(screen.getByRole('textbox', {name: 'Your thought or question'})).toHaveValue('Keep this unsent Home draft.');
  expect(ipc.createPage).not.toHaveBeenCalled(); expect(ipc.saveArtifact).not.toHaveBeenCalled();
});
it('does not apply a non-Home leave guard to ordinary Settings access', async () => {
  const user = userEvent.setup(); render(<App/>);
  await user.click(screen.getByRole('button', {name: 'Visit Agent'}));
  await screen.findByText('Agent screen');
  await user.click(screen.getByRole('button', {name: 'Sidebar Settings'}));
  expect(await screen.findByRole('dialog', {name: 'Settings'})).toBeVisible();
});
