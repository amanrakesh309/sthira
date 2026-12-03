import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './ipc';
export interface ToolLaunch { command: string; args: string[] }
export interface ExternalTool { name: string; description: string; inputSchema: Record<string,unknown> }
export interface ToolConnection { id:string; name:string; launch:ToolLaunch; tools:ExternalTool[]; enabled:boolean; revision:number }
export interface ToolDraft { name:string; launch:ToolLaunch; selected_tools:string[] }
export const listExternalTools = ():Promise<ToolConnection[]> => isTauri ? invoke('cmd_list_external_tools') : Promise.resolve([]);
export const discoverExternalTools = (launch:ToolLaunch):Promise<ExternalTool[]> => isTauri ? invoke('cmd_discover_external_tools',{launch}) : Promise.reject(new Error('Tool discovery requires the desktop app.'));
export const connectExternalTools = (draft:ToolDraft):Promise<ToolConnection> => invoke('cmd_connect_external_tools',{draft});
export const revokeExternalTools = (connectionId:string):Promise<void> => invoke('cmd_revoke_external_tools',{connectionId});
export const cancelExternalTool = (stepId:string):Promise<boolean> => invoke('cmd_cancel_request',{requestId:`external-tool:${stepId}`});
