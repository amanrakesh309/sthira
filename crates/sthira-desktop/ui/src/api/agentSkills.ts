import {invoke} from '@tauri-apps/api/core';
import {agentPresetsEnabled} from '../data/agentPresets';
import {nativeAgentPresets} from './agentPresets';

export interface AgentSkill {id:string;revision:number;name:string;purpose:string;procedureText:string;expectedOutput:string;contentDigest:string;}
export interface AgentSkillRef {id:string;revision:number;}
export interface AgentSkillSelection {id:string;expectedRevision:number;expectedContentDigest:string;}
export interface AgentRunSkillReceipt {runId:string;goal:string;skills:AgentSkill[];createdAt:number;}
/** A reviewed in-memory choice. Preset suggestions deliberately contain no digest. */
export interface AgentSkillChoice extends AgentSkillRef {contentDigest?:string;}
export const agentSkillsEnabled=()=>agentPresetsEnabled()&&import.meta.env.VITE_DEV_AGENT_SKILLS==='1';
export const skillMessage=(reason:unknown)=>(reason instanceof Error?reason.message:String(reason)).replace(/^Invariant violation:\s*/i,'');
function skill(value:unknown):value is AgentSkill {
 if(!value||typeof value!=='object')return false;
 const row=value as Partial<AgentSkill>;
 return typeof row.id==='string'&&!!row.id&&Number.isInteger(row.revision)&&Number(row.revision)>0&&typeof row.name==='string'&&!!row.name&&typeof row.purpose==='string'&&typeof row.procedureText==='string'&&typeof row.expectedOutput==='string'&&typeof row.contentDigest==='string'&&/^[a-f0-9]{64}$/.test(row.contentDigest);
}
export async function listAgentSkills():Promise<AgentSkill[]> {
 if(!agentSkillsEnabled())throw new Error('Skills are unavailable in this build.');
 if(!nativeAgentPresets())throw new Error('Skills are available in the desktop development app. Browser previews do not supply a saved skill catalog.');
 try {
  const rows=await invoke<unknown>('cmd_list_agent_skills');
  if(!Array.isArray(rows)||rows.length>3||!rows.every(skill)||new Set(rows.map(row=>row.id)).size!==rows.length)throw new Error('The desktop app returned an unavailable skill catalog.');
  return rows;
 }catch(reason){throw new Error(skillMessage(reason));}
}
export async function getAgentRunSkillReceipt(runId:string):Promise<AgentRunSkillReceipt|null> {
 if(!agentPresetsEnabled()||!nativeAgentPresets())throw new Error('Saved skill details are available in the desktop development Agent view.');
 try {
  const value=await invoke<AgentRunSkillReceipt|null>('cmd_get_agent_run_skill_receipt',{runId});
  if(value===null)return null;
  if(!value||value.runId!==runId||typeof value.goal!=='string'||!Array.isArray(value.skills)||!value.skills.length||value.skills.length>3||!value.skills.every(skill)||new Set(value.skills.map(row=>row.id)).size!==value.skills.length||!Number.isFinite(value.createdAt))throw new Error('Saved skill details are unavailable. The run has not been changed.');
  return value;
 }catch(reason){throw new Error(skillMessage(reason));}
}
export function isCurrentSkillChoice(choice:AgentSkillChoice,catalog:AgentSkill[],requireDigest=true) {
 const current=catalog.find(skill=>skill.id===choice.id);
 return !!current&&current.revision===choice.revision&&(!requireDigest||current.contentDigest===choice.contentDigest);
}
