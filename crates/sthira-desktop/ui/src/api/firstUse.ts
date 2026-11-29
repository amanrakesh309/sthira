import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './ipc';
function native<T>(cmd:string,args?:Record<string,unknown>):Promise<T>{return isTauri?invoke<T>(cmd,args):Promise.reject(new Error('First outcome setup requires the desktop app. Browser preview has not saved any project.'));}
export type FirstUseStage = 'project'|'knowledge'|'model'|'outcome';
export interface FirstUseDraft {mode:'new'|'existing'|'import'|'example';name:string;title:string;body:string;existing_project_id:string;model_id:string;stage:FirstUseStage}
export interface FirstUseView {state:{revision:number;session_id:string;draft:FirstUseDraft;project_id:string|null;example:boolean;outcome_id:string|null;exported_id:string|null};project:{id:string;name:string;pages:number}|null;model_tested:boolean;draft_enabled:boolean;outcome:{id:string;title:string;status:string;artifact_id:string|null}|null;complete:boolean;warning:string|null}
export const firstUse=()=>native<FirstUseView>('cmd_first_use');
export const updateFirstUse=(revision:number,session:string,draft:FirstUseDraft)=>native<FirstUseView>('cmd_update_first_use',{revision,session,draft});
export const chooseFirstUseProject=(revision:number,session:string)=>native<FirstUseView>('cmd_choose_first_use_project',{revision,session});
export const createFirstUseProject=(revision:number,session:string)=>native<FirstUseView>('cmd_create_first_use_project',{revision,session});
export const resetFirstUse=(revision:number,session:string)=>native<FirstUseView>('cmd_reset_first_use',{revision,session});
export const testFirstUseModel=(revision:number,session:string)=>native<FirstUseView>('cmd_test_first_use_model',{revision,session});
export const cancelFirstUseTest=(session:string)=>native<boolean>('cmd_cancel_first_use_test',{session});
export const recordFirstUseOutcome=(session:string,id:string,exported:boolean)=>native<FirstUseView>('cmd_record_first_use_outcome',{session,id,exported});
