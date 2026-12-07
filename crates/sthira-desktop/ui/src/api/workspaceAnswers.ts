import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './ipc';
export interface WorkspaceAnswer {
  model_name: string;
  semantic_used?: boolean;
  retrieval_notice?: string | null;
  claims: { text: string; source_index: number; quote: string }[];
  sources: { artifact_id: string; title: string; version: number; content_hash: string; excerpt: string }[];
  insufficient_evidence: boolean;
}
export async function askWorkspace(question: string, modelId: string, requestId: string, projectId?: string | null): Promise<WorkspaceAnswer> {
  if (!isTauri) throw new Error('Workspace answers require the desktop app and a connected model. Browser preview does not run retrieval or AI.');
  return invoke('cmd_ask_workspace', { question, modelId, requestId, projectId: projectId ?? null });
}
export async function cancelWorkspaceAnswer(requestId: string): Promise<void> {
  if (isTauri) await invoke('cmd_cancel_request', { requestId });
}
