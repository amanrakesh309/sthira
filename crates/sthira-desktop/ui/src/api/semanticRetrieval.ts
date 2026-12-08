import {invoke} from '@tauri-apps/api/core';
import {isTauri} from './ipc';
import {semanticRetrievalEnabled} from '../releaseProfile';
import {notifyAgentTasksChanged} from './workspaceAgent';
export interface SemanticStatus {enabled:boolean;indexed_model?:string|null;indexed_provider?:string|null;dimensions?:number|null;state:string;saved_pages:number;indexed_pages:number;stale_pages:number;chunks:number;message:string;run_id:string|null;updated_at:number}
export interface SemanticMatches {hits:{artifact_id:string;title:string;version:number;content_hash:string;excerpt:string;preview?:string}[];semantic_used:boolean;notice:string|null}
function requireNative(){if(!isTauri||!semanticRetrievalEnabled())throw new Error('Semantic retrieval requires an enabled development desktop session. Browser preview does not simulate embeddings.');}
export async function getSemanticStatus(){requireNative();return invoke<SemanticStatus>('cmd_semantic_index_status');}
export async function rebuildSemanticIndex(){requireNative();try{return await invoke<SemanticStatus>('cmd_rebuild_semantic_index');}finally{notifyAgentTasksChanged();}}
export async function stopSemanticIndex(){requireNative();return invoke<boolean>('cmd_stop_semantic_index');}
export async function findSemantic(query:string,requestId:string){requireNative();return invoke<SemanticMatches>('cmd_find_semantic',{query,requestId});}
export async function cancelSemanticSearch(requestId:string){if(isTauri&&semanticRetrievalEnabled())await invoke('cmd_cancel_request',{requestId});}
export function openSearchSettings(){window.dispatchEvent(new CustomEvent('sthira:open-settings',{detail:'search'}));}
