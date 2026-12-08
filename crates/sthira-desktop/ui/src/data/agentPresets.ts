import {isPublicBeta} from '../releaseProfile';
import type {AgentPresetRecord} from '../api/agentPresets';
import catalog from './agentPresets.json';

export const agentPresetsEnabled=()=>import.meta.env.DEV&&import.meta.env.VITE_DEV_AGENT_PRESETS==='1'&&!isPublicBeta();
export type AgentPreset = AgentPresetRecord;

// Shared read-only examples also support instruction-only use without native authoring.
export const agentPresets: AgentPreset[] = catalog.map(preset => ({
  ...preset,
  revision: 1,
  builtIn: true,
  archived: false,
  createdAt: 0,
  updatedAt: 0,
}));
