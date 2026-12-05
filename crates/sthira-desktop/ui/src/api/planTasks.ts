import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './ipc';
import { notifyAgentTasksChanged } from './workspaceAgent';
async function command(name:string,args:Record<string,unknown>){if(!isTauri)throw new Error('Plan tasks require the desktop app and a configured model.');const value=await invoke(name,args);notifyAgentTasksChanged();return value;}
export const startPlanTask=(artifactId:string,goal:string,modelId?:string|null,templateId?:string|null,projectId?:string|null)=>command('cmd_start_plan_task',{artifactId,goal,modelId,templateId,projectId});
export const stopPlanTask=(id:string)=>command('cmd_stop_plan_task',{id});
export const retryPlanTask=(id:string)=>command('cmd_retry_plan_task',{id});
