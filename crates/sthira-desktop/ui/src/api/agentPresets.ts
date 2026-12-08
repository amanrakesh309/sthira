import type {AgentSkillRef} from './agentSkills';
import {invoke} from '@tauri-apps/api/core';
import {agentPresets, agentPresetsEnabled} from '../data/agentPresets';

export interface AgentPresetDraft {
  name: string;
  purpose: string;
  instructions: string;
  outcome: string;
  exampleInput: string;
  exampleOutput: string;
  needs: string | null;
  allowEdits: boolean;
  preferredModelId: string | null;
  preferredProjectId: string | null;
  preferredToolConnectionIds: string[];
  suggestedSkills?: AgentSkillRef[];
}
export interface AgentPresetRecord extends AgentPresetDraft {
  id: string;
  revision: number;
  builtIn: boolean;
  archived: boolean;
  createdAt: number;
  updatedAt: number;
}
export interface AgentPresetSelection {id: string; expectedRevision: number;}

export const nativeAgentPresets = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
/** Static instruction previews only. No browser persistence or simulated agent execution. */
export function builtinAgentPresetPreviews(): AgentPresetRecord[] {
  return agentPresets.map(preset => ({...preset, needs: preset.needs ?? null, revision: 1, builtIn: true, archived: false, createdAt: 0, updatedAt: 0, preferredModelId: null, preferredProjectId: null, preferredToolConnectionIds: []}));
}
function requireAuthoring() {
  if (!nativeAgentPresets()) throw new Error('Personal preset editing is available in the desktop development app. Browser previews do not save presets.');
  if (!agentPresetsEnabled()) throw new Error('Enable the development Agent preset library before editing personal presets.');
}
export async function listAgentPresets(includeArchived = false): Promise<AgentPresetRecord[]> {
  if (!nativeAgentPresets()) return builtinAgentPresetPreviews();
  const rows = await invoke<AgentPresetRecord[]>('cmd_list_agent_presets', {includeArchived});
  if (!Array.isArray(rows)) throw new Error('The desktop app returned an unavailable personal preset catalog.');
  return rows;
}
export async function createAgentPreset(draft: AgentPresetDraft): Promise<AgentPresetRecord> {
  requireAuthoring(); return invoke('cmd_create_agent_preset', {draft});
}
export async function updateAgentPreset(id: string, expectedRevision: number, draft: AgentPresetDraft): Promise<AgentPresetRecord> {
  requireAuthoring(); return invoke('cmd_update_agent_preset', {id, expectedRevision, draft});
}
export async function duplicateAgentPreset(id: string, expectedRevision: number): Promise<AgentPresetRecord> {
  requireAuthoring(); return invoke('cmd_duplicate_agent_preset', {id, expectedRevision});
}
export async function setAgentPresetArchived(id: string, expectedRevision: number, archived: boolean): Promise<AgentPresetRecord> {
  requireAuthoring(); return invoke('cmd_set_agent_preset_archived', {id, expectedRevision, archived});
}
