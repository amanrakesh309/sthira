import {act, cleanup, render, screen, waitFor, within} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {AgentPresetLibrary} from '../components/AgentPresetLibrary';
const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({invoke}));
const builtin = {id: 'research', revision: 1, name: 'Research companion', purpose: 'Review evidence', instructions: 'Read saved evidence and cite it.', outcome: 'A grounded answer', exampleInput: 'Review my notes', exampleOutput: 'One supported claim.', needs: null, allowEdits: false, builtIn: true, archived: false, createdAt: 0, updatedAt: 0, preferredModelId: null, preferredProjectId: null, preferredToolConnectionIds: [] as string[]};
const personal = {...builtin, id: 'personal-qa', revision: 3, name: 'QA Personal reviewer', purpose: 'Check the draft reasoning', instructions: 'Use QA saved evidence and name assumptions.', builtIn: false, createdAt: 100, updatedAt: 200};
let rows: typeof builtin[];
beforeEach(() => {
  vi.stubEnv('DEV', true); vi.stubEnv('VITE_DEV_AGENT_PRESETS', '1'); vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '');
  Object.defineProperty(window, '__TAURI_INTERNALS__', {configurable: true, value: {}});
  rows = [structuredClone(builtin), structuredClone(personal)];
  invoke.mockReset().mockImplementation(async (command: string, args: any) => {
    if (command === 'cmd_list_agent_presets') return rows;
    if (command === 'cmd_create_agent_preset') {const row = {...args.draft, id: 'new-qa', revision: 1, builtIn: false, archived: false, createdAt: 300, updatedAt: 300}; rows = [...rows, row]; return row;}
    if (command === 'cmd_update_agent_preset') {const row = {...rows.find(item => item.id === args.id)!, ...args.draft, revision: args.expectedRevision + 1}; rows = rows.map(item => item.id === row.id ? row : item); return row;}
    if (command === 'cmd_duplicate_agent_preset') {const row = {...rows.find(item => item.id === args.id)!, id: 'copy-qa', name: 'Research companion (copy)', revision: 1, builtIn: false}; rows = [...rows, row]; return row;}
    if (command === 'cmd_set_agent_preset_archived') {const row = {...rows.find(item => item.id === args.id)!, archived: args.archived, revision: args.expectedRevision + 1}; rows = rows.map(item => item.id === row.id ? row : item); return row;}
    throw new Error(`Unexpected command ${command}`);
  });
});
afterEach(() => {cleanup(); vi.unstubAllEnvs(); Object.defineProperty(window, '__TAURI_INTERNALS__', {configurable: true, value: {}});});
async function browse(user: ReturnType<typeof userEvent.setup>) {await user.click(screen.getByRole('button', {name: 'Browse presets'})); await screen.findByRole('button', {name: /^QA Personal reviewer/});}
async function fillNew(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByLabelText('Preset name'), 'QA Source check');
  await user.type(screen.getByLabelText('Purpose'), 'Compare the saved evidence');
  await user.type(screen.getByLabelText('Instructions'), 'Read the selected pages and cite each claim.');
  await user.type(screen.getByLabelText(/^Expected outcome/), 'Claims, assumptions and one question.');
}
function noRuns() {expect(invoke.mock.calls.every(([command]) => ['cmd_list_agent_presets', 'cmd_create_agent_preset', 'cmd_update_agent_preset', 'cmd_duplicate_agent_preset', 'cmd_set_agent_preset_archived'].includes(command))).toBe(true);}

it('loads native personal presets and uses their versioned identity without starting work', async () => {
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal="" onUse={use} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: /^QA Personal reviewer/}));
  expect(screen.getByRole('region', {name: 'QA Personal reviewer preview'})).toHaveTextContent('A grounded answer');
  expect(use).not.toHaveBeenCalled(); await user.click(screen.getByRole('button', {name: 'Use this preset'}));
  expect(use).toHaveBeenCalledWith('QA Personal reviewer\n\nUse QA saved evidence and name assumptions.', false, {id: 'personal-qa', expectedRevision: 3}, 'QA Personal reviewer');
  noRuns();
});
it('creates a read-only personal preset only after Save and keeps Agent setup unchanged', async () => {
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal="OWNER DRAFT" onUse={use} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'}));
  expect(screen.getByLabelText('Preset name')).toHaveFocus();
  expect(screen.getByRole('checkbox', {name: /Prefer change proposals/})).not.toBeChecked();
  await fillNew(user); expect(use).not.toHaveBeenCalled();
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_create_agent_preset')).toBe(false);
  await user.click(screen.getByRole('button', {name: 'Save preset'}));
  expect(await screen.findByRole('button', {name: /^QA Source check/})).toBeVisible();
  expect(invoke).toHaveBeenCalledWith('cmd_create_agent_preset', {draft: {name: 'QA Source check', purpose: 'Compare the saved evidence', instructions: 'Read the selected pages and cite each claim.', outcome: 'Claims, assumptions and one question.', exampleInput: '', exampleOutput: '', needs: null, allowEdits: false, preferredModelId: null, preferredProjectId: null, preferredToolConnectionIds: []}});
  expect(use).not.toHaveBeenCalled(); noRuns();
});
it('retains cancelled new fields when the library is closed and reopened', async () => {
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'})); await fillNew(user);
  await user.click(screen.getByRole('button', {name: 'Cancel editing'}));
  await user.click(screen.getByRole('button', {name: 'Close presets'}));
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'}));
  expect(screen.getByLabelText('Preset name')).toHaveValue('QA Source check');
  expect(screen.getByLabelText('Instructions')).toHaveValue('Read the selected pages and cite each claim.');
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_create_agent_preset')).toBe(false);
});
it('preserves stale edit fields and the original revision through cancellation and reopening', async () => {
  const original = invoke.getMockImplementation()!;
  invoke.mockImplementation((command, args) => command === 'cmd_update_agent_preset' ? Promise.reject(new Error('This preset changed. Reload before saving.')) : original(command, args));
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="OWNER DRAFT" onUse={vi.fn()} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: /^QA Personal reviewer/})); await user.click(screen.getByRole('button', {name: 'Edit preset'}));
  await user.clear(screen.getByLabelText('Instructions')); await user.type(screen.getByLabelText('Instructions'), 'Keep this unsaved correction.');
  await user.click(screen.getByRole('button', {name: 'Save preset'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('This preset changed');
  expect(screen.getByLabelText('Instructions')).toHaveValue('Keep this unsaved correction.');
  expect(invoke).toHaveBeenCalledWith('cmd_update_agent_preset', expect.objectContaining({id: 'personal-qa', expectedRevision: 3, draft: expect.objectContaining({instructions: 'Keep this unsaved correction.'})}));
  await user.click(screen.getByRole('button', {name: 'Cancel editing'})); await user.click(screen.getByRole('button', {name: 'Edit preset'}));
  expect(screen.getByLabelText('Instructions')).toHaveValue('Keep this unsaved correction.');
});
it('duplicates a built-in for editing without exposing built-in content edits', async () => {
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: /^Research companion/}));
  expect(screen.queryByRole('button', {name: 'Edit preset'})).not.toBeInTheDocument();
  await user.click(screen.getByRole('button', {name: 'Duplicate preset'}));
  expect(await screen.findByRole('button', {name: /^Research companion \(copy\)/})).toBeVisible();
  expect(invoke).toHaveBeenCalledWith('cmd_duplicate_agent_preset', {id: 'research', expectedRevision: 1});
  await user.click(screen.getByRole('button', {name: 'Edit preset'}));
  expect(screen.getByLabelText('Preset name')).toHaveValue('Research companion (copy)'); noRuns();
});
it('archives and restores the same personal preset with current revisions', async () => {
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: /^QA Personal reviewer/})); await user.click(screen.getByRole('button', {name: 'Archive preset'}));
  await waitFor(() => expect(screen.queryByRole('button', {name: /^QA Personal reviewer/})).not.toBeInTheDocument());
  expect(invoke).toHaveBeenCalledWith('cmd_set_agent_preset_archived', {id: 'personal-qa', expectedRevision: 3, archived: true});
  await user.click(screen.getByRole('checkbox', {name: 'Show archived presets'})); await user.click(screen.getByRole('button', {name: /^QA Personal reviewer/}));
  expect(screen.getByRole('button', {name: 'Use this preset'})).toBeDisabled();
  await user.click(screen.getByRole('button', {name: 'Restore preset'}));
  expect(invoke).toHaveBeenCalledWith('cmd_set_agent_preset_archived', {id: 'personal-qa', expectedRevision: 4, archived: false});
  expect(await screen.findByRole('button', {name: 'Use this preset'})).toBeEnabled(); noRuns();
});
it('stores current setup only as explicit suggestions and identifies missing dependencies', async () => {
  const user = userEvent.setup(), use = vi.fn();
  render(<AgentPresetLibrary goal="" onUse={use} disabled={false} currentSetup={{modelId: 'model-qa', projectId: 'project-qa', toolConnectionIds: ['missing-tool']}} dependencies={{models: [{id: 'model-qa', name: 'QA Local Model'}], projects: [{id: 'project-qa', name: 'QA Research'}], tools: []}}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'})); await fillNew(user);
  await user.click(screen.getByText('Optional setup suggestions'));
  await user.click(screen.getByRole('checkbox', {name: 'Remember current setup as suggestions'}));
  await user.click(screen.getByRole('button', {name: 'Save preset'})); await screen.findByRole('button', {name: /^QA Source check/});
  expect(invoke).toHaveBeenCalledWith('cmd_create_agent_preset', {draft: expect.objectContaining({preferredModelId: 'model-qa', preferredProjectId: 'project-qa', preferredToolConnectionIds: ['missing-tool']})});
  expect(screen.getByRole('region', {name: 'QA Source check preview'})).toHaveTextContent('QA Local Model');
  expect(screen.getByRole('region', {name: 'QA Source check preview'})).toHaveTextContent('QA Research');
  expect(screen.getByRole('region', {name: 'QA Source check preview'})).toHaveTextContent('Unavailable tool');
  expect(use).not.toHaveBeenCalled(); noRuns();
});
it('retains an unsent goal through Cancel and requires explicit append or replacement', async () => {
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal="OWNER UNSENT GOAL" onUse={use} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: /^QA Personal reviewer/})); await user.click(screen.getByRole('button', {name: 'Use this preset'}));
  const confirm = screen.getByRole('group', {name: 'Keep your unsent goal'}); await user.click(within(confirm).getByRole('button', {name: 'Cancel'})); expect(use).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', {name: 'Use this preset'})); await user.click(screen.getByRole('button', {name: 'Append instructions'}));
  expect(use).toHaveBeenCalledWith('OWNER UNSENT GOAL\n\nQA Personal reviewer\n\nUse QA saved evidence and name assumptions.', false, {id: 'personal-qa', expectedRevision: 3}, 'QA Personal reviewer');
});
it('notifies the host of dirty and pending editing and ignores a save after vault reset', async () => {
  let finish!: (row: typeof builtin) => void; const original = invoke.getMockImplementation()!;
  invoke.mockImplementation((command, args) => command === 'cmd_create_agent_preset' ? new Promise(resolve => {finish = resolve;}) : original(command, args));
  const user = userEvent.setup(), change = vi.fn(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false} onDraftChange={change}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'})); await fillNew(user);
  await waitFor(() => expect(change).toHaveBeenLastCalledWith(true, false));
  await user.click(screen.getByRole('button', {name: 'Save preset'})); await waitFor(() => expect(change).toHaveBeenLastCalledWith(true, true));
  expect(screen.getByRole('button', {name: 'Cancel editing'})).toBeDisabled();
  act(() => window.dispatchEvent(new Event('sthira:vault-reset')));
  await act(async () => finish({...personal, id: 'old-vault', name: 'Old vault late preset'}));
  expect(screen.queryByRole('button', {name: /^Old vault late preset/})).not.toBeInTheDocument();
  expect(screen.queryByLabelText('Preset name')).not.toBeInTheDocument();
  expect(change).toHaveBeenLastCalledWith(false, false);
});
it('falls back to instruction-only built-ins when the native catalog is unavailable', async () => {
  invoke.mockRejectedValue(new Error('Personal preset commands unavailable in this build.'));
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal="" onUse={use} disabled={false}/>);
  await user.click(screen.getByRole('button', {name: 'Browse presets'}));
  await user.click(await screen.findByRole('button', {name: /^Research companion/}));
  expect(screen.getByRole('button', {name: 'New preset'})).toBeDisabled();
  expect(screen.getByText(/Personal preset editing is unavailable/)).toBeVisible();
  await user.click(screen.getByRole('button', {name: 'Use this preset'}));
  expect(use).toHaveBeenCalledWith(expect.any(String), false, undefined, 'Research companion');
  noRuns();
});
it('keeps browser preview read-only without fake persistence or native commands', async () => {
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false}/>);
  await user.click(screen.getByRole('button', {name: 'Browse presets'}));
  await user.click(await screen.findByRole('button', {name: /^Research companion/}));
  expect(screen.getByRole('button', {name: 'New preset'})).toBeDisabled();
  expect(screen.getByText(/Browser previews do not save presets/)).toBeVisible();
  expect(invoke).not.toHaveBeenCalled();
});

it('keeps cancelled and closed preset drafts guarded until explicit discard', async () => {
  const user = userEvent.setup(), change = vi.fn(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false} onDraftChange={change}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'})); await fillNew(user);
  await user.click(screen.getByRole('button', {name: 'Cancel editing'}));
  expect(change).toHaveBeenLastCalledWith(true, false);
  await user.click(screen.getByRole('button', {name: 'Close presets'}));
  expect(change).toHaveBeenLastCalledWith(true, false);
  await user.click(screen.getByRole('button', {name: 'Resume preset draft'}));
  expect(screen.getByLabelText('Preset name')).toHaveValue('QA Source check');
  await user.click(screen.getByRole('button', {name: 'Cancel editing'}));
  await user.click(screen.getByRole('button', {name: 'Discard preset draft'}));
  expect(change).toHaveBeenLastCalledWith(false, false);
  expect(screen.queryByRole('button', {name: 'Resume preset draft'})).not.toBeInTheDocument();
  noRuns();
});

it('saves a simple personal preset without an optional illustrative outcome', async () => {
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'}));
  await user.type(screen.getByLabelText('Preset name'), 'QA Short focus');
  await user.type(screen.getByLabelText('Purpose'), 'Review source claims');
  await user.type(screen.getByLabelText('Instructions'), 'Cite the saved pages and state uncertainty.');
  expect(screen.getByRole('button', {name: 'Save preset'})).toBeEnabled();
  await user.click(screen.getByRole('button', {name: 'Save preset'}));
  expect(await screen.findByRole('button', {name: /^QA Short focus/})).toBeVisible();
  expect(invoke).toHaveBeenCalledWith('cmd_create_agent_preset', {draft: expect.objectContaining({name: 'QA Short focus', outcome: ''})}); noRuns();
});

it('reloads a stale saved version only after explicit confirmation and advances the edit basis', async () => {
  const original = invoke.getMockImplementation()!; let stale = true;
  invoke.mockImplementation((command, args) => {
    if (command === 'cmd_update_agent_preset' && stale) {stale = false; return Promise.reject(new Error('This preset changed. Reload before saving.'));}
    return original(command, args);
  });
  const user = userEvent.setup(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: /^QA Personal reviewer/})); await user.click(screen.getByRole('button', {name: 'Edit preset'}));
  await user.clear(screen.getByLabelText('Instructions')); await user.type(screen.getByLabelText('Instructions'), 'My retained draft.');
  rows = [builtin, {...personal, revision: 4, instructions: 'Latest saved procedure.'}];
  await user.click(screen.getByRole('button', {name: 'Save preset'})); await screen.findByRole('alert');
  await user.click(screen.getByRole('button', {name: 'Reload saved preset'}));
  expect(screen.getByLabelText('Instructions')).toHaveValue('My retained draft.');
  await user.click(screen.getByRole('button', {name: 'Keep editing'}));
  expect(screen.getByLabelText('Instructions')).toHaveValue('My retained draft.');
  await user.click(screen.getByRole('button', {name: 'Reload saved preset'})); await user.click(screen.getByRole('button', {name: 'Load saved version'}));
  await waitFor(() => expect(screen.getByLabelText('Instructions')).toHaveValue('Latest saved procedure.'));
  await user.type(screen.getByLabelText('Instructions'), ' Reapplied correction.');
  await user.click(screen.getByRole('button', {name: 'Save preset'}));
  await waitFor(() => expect(screen.queryByLabelText('Preset name')).not.toBeInTheDocument());
  expect(invoke).toHaveBeenLastCalledWith('cmd_update_agent_preset', expect.objectContaining({id: 'personal-qa', expectedRevision: 4, draft: expect.objectContaining({instructions: 'Latest saved procedure. Reapplied correction.'})})); noRuns();
});

it('disables Save honestly if native authoring becomes unavailable while a draft is retained', async () => {
  const original = invoke.getMockImplementation()!; let unavailable = false;
  invoke.mockImplementation((command, args) => command === 'cmd_list_agent_presets' && unavailable ? Promise.reject(new Error('Native authoring unavailable.')) : original(command, args));
  const user = userEvent.setup(), change = vi.fn(); render(<AgentPresetLibrary goal="" onUse={vi.fn()} disabled={false} onDraftChange={change}/>);
  await browse(user); await user.click(screen.getByRole('button', {name: 'New preset'})); await fillNew(user);
  await user.click(screen.getByRole('button', {name: 'Cancel editing'})); await user.click(screen.getByRole('button', {name: 'Close presets'}));
  unavailable = true; await user.click(screen.getByRole('button', {name: 'Resume preset draft'}));
  expect(await screen.findByText(/Personal preset editing is unavailable/)).toBeVisible();
  expect(screen.getByRole('button', {name: 'Save preset'})).toBeDisabled();
  expect(screen.getByLabelText('Instructions')).toHaveValue('Read the selected pages and cite each claim.');
  expect(screen.getByLabelText('Instructions')).toBeEnabled();
  await user.click(screen.getByRole('button', {name: 'Cancel editing'}));
  expect(screen.getByRole('button', {name: 'Discard preset draft'})).toBeEnabled();
  expect(change).toHaveBeenLastCalledWith(true, false);
  expect(invoke.mock.calls.some(([command]) => command === 'cmd_create_agent_preset')).toBe(false); noRuns();
});

it('uses a saved preset whose composed text is exactly 8,000 UTF-8 bytes without truncation', async () => {
  rows = [{...personal, name: 'é', instructions: 'a'.repeat(7996)}];
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal="" onUse={use} disabled={false}/>);
  await user.click(screen.getByRole('button', {name: 'Browse presets'})); await user.click(await screen.findByRole('button', {name: /^é/}));
  await user.click(screen.getByRole('button', {name: 'Use this preset'}));
  expect(use).toHaveBeenCalledWith('é\n\n' + 'a'.repeat(7996), false, {id: 'personal-qa', expectedRevision: 3}, 'é');
  expect(screen.queryByRole('alert')).not.toBeInTheDocument(); noRuns();
});
it('appends at exactly 8,000 UTF-8 bytes while retaining every word of the current goal', async () => {
  rows = [{...personal, name: 'é', instructions: 'ab'}];
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal={'é'.repeat(3996)} onUse={use} disabled={false}/>);
  await user.click(screen.getByRole('button', {name: 'Browse presets'})); await user.click(await screen.findByRole('button', {name: /^é/}));
  await user.click(screen.getByRole('button', {name: 'Use this preset'})); await user.click(screen.getByRole('button', {name: 'Append instructions'}));
  expect(use).toHaveBeenCalledWith('é'.repeat(3996) + '\n\né\n\nab', false, {id: 'personal-qa', expectedRevision: 3}, 'é');
  expect(screen.queryByRole('alert')).not.toBeInTheDocument(); noRuns();
});
it('refuses multibyte append beyond 8,000 UTF-8 bytes without changing the current goal', async () => {
  rows = [{...personal, name: 'é', instructions: 'ab'}];
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal={'é'.repeat(3997)} onUse={use} disabled={false}/>);
  await user.click(screen.getByRole('button', {name: 'Browse presets'})); await user.click(await screen.findByRole('button', {name: /^é/}));
  await user.click(screen.getByRole('button', {name: 'Use this preset'})); await user.click(screen.getByRole('button', {name: 'Append instructions'}));
  expect(screen.getByRole('alert')).toHaveTextContent(/8,000.*UTF-8 byte/);
  expect(use).not.toHaveBeenCalled();
  expect(screen.getByRole('group', {name: 'Keep your unsent goal'})).toBeVisible(); noRuns();
});
it('refuses a one-byte overflow in composed preset text without truncating instructions', async () => {
  rows = [{...personal, name: 'é', instructions: 'a'.repeat(7997)}];
  const user = userEvent.setup(), use = vi.fn(); render(<AgentPresetLibrary goal="" onUse={use} disabled={false}/>);
  await user.click(screen.getByRole('button', {name: 'Browse presets'})); await user.click(await screen.findByRole('button', {name: /^é/}));
  await user.click(screen.getByRole('button', {name: 'Use this preset'}));
  expect(screen.getByRole('alert')).toHaveTextContent(/8,000.*UTF-8 byte/);
  expect(use).not.toHaveBeenCalled();
  expect(screen.getByRole('region', {name: 'é preview'})).toHaveTextContent('a'.repeat(7997)); noRuns();
});
