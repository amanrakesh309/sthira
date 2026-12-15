import {invoke} from '@tauri-apps/api/core';
import {isTauri} from './ipc';
import {capabilitySetupEnabled} from '../releaseProfile';
export interface CapabilityCheck {message:string;model_id?:string;model_name?:string;provider_name?:string;dimensions?:number}
function requireNative(){if(!isTauri||!capabilitySetupEnabled())throw new Error('Capability checks require an enabled development desktop session. Browser preview does not simulate model tests.');}
export function checkModelCapability(modelId:string,capability:'generation'|'agent_actions',requestId:string){requireNative();return invoke<CapabilityCheck>('cmd_check_model_capability',{modelId,capability,requestId});}
export function checkEmbeddingCapability(requestId:string){requireNative();return invoke<CapabilityCheck>('cmd_check_embedding_capability',{requestId});}
export async function cancelCapabilityCheck(requestId:string){if(isTauri&&capabilitySetupEnabled())await invoke('cmd_cancel_request',{requestId});}
export function speechReadiness(){requireNative();return invoke<{dictationRuntime:boolean;dictationModel:boolean}>('cmd_speech_status');}
