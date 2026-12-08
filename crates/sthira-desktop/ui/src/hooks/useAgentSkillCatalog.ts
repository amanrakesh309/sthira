import {useEffect,useRef,useState} from 'react';
import {agentSkillsEnabled,listAgentSkills,skillMessage,type AgentSkill} from '../api/agentSkills';
export interface AgentSkillCatalog {skills:AgentSkill[];loading:boolean;error:string;refresh:()=>void;}
/** Native definitions are the only preview authority. No browser catalog or inference. */
export function useAgentSkillCatalog(enabled=agentSkillsEnabled()):AgentSkillCatalog {
 const [skills,setSkills]=useState<AgentSkill[]>([]),[loading,setLoading]=useState(false),[error,setError]=useState(''),[reload,setReload]=useState(0);
 const generation=useRef(0);
 useEffect(()=>{
  const reset=()=>{generation.current++;setSkills([]);setError('');setLoading(false);setReload(value=>value+1);};
  window.addEventListener('sthira:vault-reset',reset);return()=>{generation.current++;window.removeEventListener('sthira:vault-reset',reset);};
 },[]);
 useEffect(()=>{
  if(!enabled)return;
  let current=true;const token=generation.current;setLoading(true);setError('');
  void listAgentSkills().then(rows=>{if(current&&token===generation.current)setSkills(rows);}).catch(reason=>{if(current&&token===generation.current){setSkills([]);setError(skillMessage(reason));}}).finally(()=>{if(current&&token===generation.current)setLoading(false);});
  return()=>{current=false;};
 },[enabled,reload]);
 return {skills,loading,error,refresh:()=>setReload(value=>value+1)};
}
