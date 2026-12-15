import {invoke} from '@tauri-apps/api/core';
import {isTauri} from './ipc';
export interface LocalSearchStatus {saved_items:number;indexed_items:number;stale_entries:number}
async function read(command:string){
 if(!isTauri)throw new Error('Search diagnostics require the desktop app.');
 const value=await invoke<LocalSearchStatus>(command);
 if(!value||![value.saved_items,value.indexed_items,value.stale_entries].every(n=>Number.isSafeInteger(n)&&n>=0)||value.indexed_items>value.saved_items)throw new Error('Search status is unavailable. Retry to check again.');
 return value;
}
export const getLocalSearchStatus=()=>read('cmd_local_search_status');
export const rebuildLocalSearchIndex=()=>read('cmd_rebuild_local_search_index');
