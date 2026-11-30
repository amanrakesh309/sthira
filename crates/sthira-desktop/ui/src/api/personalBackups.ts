import { invoke } from '@tauri-apps/api/core';
export interface PersonalBackupInfo { vaultPath: string; supported: boolean; maxBytes: number; running?: boolean; outcome?: { kind: string; path: string | null; warning: string | null; error: string | null } | null }
export interface BackupSummary { capturedAtMs: number; checksumSha256: string; counts: Record<string, number>; markdownFiles: number; mediaFiles?: number; bytes: number }
export interface PersonalRestorePreview { ticketId: string; destination: string; expiresAtMs: number; summary: BackupSummary }
export interface RecoveryReceipt { path: string; warning: string | null }
export const personalBackupInfo = () => invoke<PersonalBackupInfo>('cmd_personal_backup_info');
export const createPersonalBackup = () => invoke<RecoveryReceipt | null>('cmd_create_personal_backup');
export const previewPersonalRestore = () => invoke<PersonalRestorePreview | null>('cmd_preview_personal_restore');
export const restorePersonalBackup = (ticketId: string) => invoke<RecoveryReceipt>('cmd_restore_personal_backup', { ticketId });
export const cancelPersonalRecovery = () => invoke<boolean>('cmd_cancel_personal_recovery');
export const discardPersonalRestore = () => invoke<void>('cmd_discard_personal_restore');
export const openRestoredVault = () => invoke<void>('cmd_open_restored_vault');
