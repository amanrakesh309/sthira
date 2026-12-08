import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {builtinAgentPresetPreviews, createAgentPreset, duplicateAgentPreset, listAgentPresets, setAgentPresetArchived, updateAgentPreset, type AgentPresetDraft} from '../api/agentPresets';
const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({invoke}));
const draft: AgentPresetDraft = {name: 'QA focus', purpose: 'Review the evidence', instructions: 'Cite saved pages.', outcome: '', exampleInput: '', exampleOutput: '', needs: null, allowEdits: false, preferredModelId: null, preferredProjectId: null, preferredToolConnectionIds: []};
beforeEach(() => {invoke.mockReset(); vi.stubEnv('DEV', true); vi.stubEnv('VITE_DEV_AGENT_PRESETS', '1'); vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', ''); Object.defineProperty(window, '__TAURI_INTERNALS__', {configurable: true, value: {}});});
afterEach(() => {vi.unstubAllEnvs(); Object.defineProperty(window, '__TAURI_INTERNALS__', {configurable: true, value: {}});});
it('keeps browser instructions read-only with fresh copies and no simulated persistence', async () => {
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  const before = {...localStorage}; const preview = await listAgentPresets();
  expect(preview[0].name).toBe('Research companion'); preview[0].name = 'Changed preview'; preview[0].preferredToolConnectionIds.push('fake-tool');
  expect((await listAgentPresets())[0].name).toBe('Research companion');
  expect(builtinAgentPresetPreviews()[0].preferredToolConnectionIds).toEqual([]);
  await expect(createAgentPreset(draft)).rejects.toThrow(/Browser previews do not save presets/);
  await expect(updateAgentPreset('qa', 3, draft)).rejects.toThrow(/Browser previews do not save presets/);
  await expect(duplicateAgentPreset('qa', 3)).rejects.toThrow(/Browser previews do not save presets/);
  await expect(setAgentPresetArchived('qa', 3, true)).rejects.toThrow(/Browser previews do not save presets/);
  expect({...localStorage}).toEqual(before); expect(invoke).not.toHaveBeenCalled();
});
it('blocks every authoring command when the renderer experiment is disabled', async () => {
  vi.stubEnv('VITE_DEV_AGENT_PRESETS', '');
  const attempts = await Promise.allSettled([createAgentPreset(draft), updateAgentPreset('qa', 3, draft), duplicateAgentPreset('qa', 3), setAgentPresetArchived('qa', 3, true)]);
  expect(attempts.map(item => item.status)).toEqual(['rejected', 'rejected', 'rejected', 'rejected']); expect(invoke).not.toHaveBeenCalled();
});
it('reports an invalid native catalog instead of pretending it was loaded', async () => {
  invoke.mockResolvedValue(null);
  await expect(listAgentPresets(true)).rejects.toThrow(/unavailable personal preset catalog/);
  expect(invoke).toHaveBeenCalledWith('cmd_list_agent_presets', {includeArchived: true});
});
