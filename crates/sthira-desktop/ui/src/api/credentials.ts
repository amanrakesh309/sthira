import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './ipc';

export interface CredentialStorageStatus {
  message: string | null;
  migrationRequired: boolean;
  cleanupPending: boolean;
}

export async function getCredentialStorageStatus(): Promise<CredentialStorageStatus> {
  if (!isTauri) return { message: null, migrationRequired: false, cleanupPending: false };
  return invoke<CredentialStorageStatus>('cmd_get_credential_storage_status');
}
