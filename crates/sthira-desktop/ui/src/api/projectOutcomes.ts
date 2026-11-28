import { invoke } from '@tauri-apps/api/core';
export type OutcomeKind = 'technical_case_study' | 'performance_self_review';
export interface OutcomeOptions { kind: OutcomeKind; audience: string; length: string; tone: string; period_from: string | null; period_to: string | null }
export interface OutcomeRequest { request_id: string; project_id: string; source_ids: string[]; model_id: string; options: OutcomeOptions }
export interface OutcomeSource { id: string; title: string; authorship: string; version: number; content_hash: string; membership_revision: number; content_md: string }
export interface OutcomeEvidence { source_id: string; quote: string }
export interface OutcomeRun {
  id: string; status: string; revision: number; title: string; draft_md: string; error: string | null; stale: string | null; artifact_id: string | null;
  input: { request: OutcomeRequest; project_name: string; sources: OutcomeSource[]; model: { id: string; name: string; provider_name: string } };
  result: { title: string; gaps: string[]; sections: { key: string; paragraphs: { text: string; kind: string; ownership: string; evidence: OutcomeEvidence[] }[] }[] } | null;
}
export interface OutcomeSummary { id: string; kind: OutcomeKind; title: string; status: string; created_at: number }
export const outcomeSources = (projectId: string) => invoke<OutcomeSource[]>('cmd_outcome_sources', { projectId });
export const prepareOutcome = (request: OutcomeRequest) => invoke<OutcomeRun>('cmd_prepare_outcome', { request });
export const getOutcome = (id: string) => invoke<OutcomeRun>('cmd_get_outcome', { id });
export const outcomeHistory = (projectId: string) => invoke<OutcomeSummary[]>('cmd_outcome_history', { projectId });
export const generateOutcome = (id: string) => invoke<OutcomeRun>('cmd_generate_outcome', { id });
export const stopOutcome = (id: string, dismiss: boolean) => invoke<OutcomeRun>('cmd_stop_outcome', { id, dismiss });
export const editOutcome = (id: string, revision: number, title: string, body: string) => invoke<OutcomeRun>('cmd_edit_outcome', { id, revision, title, body });
export const saveOutcome = (id: string, revision: number) => invoke<{artifact_id: string; mirror_warning: string | null}>('cmd_save_outcome', { id, revision });
export const outcomeMarkdown = (id: string) => invoke<string>('cmd_outcome_markdown', { id });
export const exportOutcome = (id: string) => invoke<string | null>('cmd_export_outcome', { id });
