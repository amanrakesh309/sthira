import {useId,useRef,useState} from 'react';
import {isCurrentSkillChoice,type AgentSkill,type AgentSkillChoice,type AgentSkillRef,type AgentRunSkillReceipt} from '../api/agentSkills';
import type {AgentSkillCatalog} from '../hooks/useAgentSkillCatalog';
import '../styles/agent-skills.css';
function Preview({skill}:{skill:AgentSkill}) {return <div className="agent-skill-preview"><p className="agent-helper">{skill.name} · r{skill.revision}</p><p>{skill.purpose}</p><h5>Procedure</h5><p className="agent-skill-text">{skill.procedureText}</p><h5>Expected output</h5><p>{skill.expectedOutput}</p><p className="agent-helper">Guidance for this run. It adds no tools, source access or permissions.</p></div>;}
interface Props {value:AgentSkillChoice[];onChange:(value:AgentSkillChoice[])=>void;catalog:AgentSkillCatalog;disabled:boolean;suggested?:AgentSkillRef[];kind?:'run'|'suggested';}
export function AgentSkillPicker({value,onChange,catalog,disabled,suggested=[],kind='run'}:Props) {
 const [preview,setPreview]=useState<string|null>(null),names=useRef(new Map<string,string>());
 const errorId=useId();const currentChoice=(skill:AgentSkill):AgentSkillChoice=>({id:skill.id,revision:skill.revision,...(kind==='run'?{contentDigest:skill.contentDigest}:{})});
 for(const skill of catalog.skills)names.current.set(skill.id,skill.name);
 const remove=(id:string)=>onChange(value.filter(choice=>choice.id!==id));
 const update=(skill:AgentSkill)=>{onChange(value.map(choice=>choice.id===skill.id?currentChoice(skill):choice));setPreview(null);};
 const unresolved=value.filter(choice=>!isCurrentSkillChoice(choice,catalog.skills,kind==='run'));
 return <details className="agent-skills" onKeyDown={event=>{if(event.key==='Escape'){event.preventDefault();event.stopPropagation();event.currentTarget.open=false;setPreview(null);event.currentTarget.querySelector('summary')?.focus();}}}>
  <summary>{kind==='run'?'Skills (optional)':'Suggested skills (optional)'}{value.length>0&&<span> · {value.length} selected</span>}{unresolved.length>0&&<span> · <strong>Needs review</strong></span>}{catalog.loading&&value.length>0&&!unresolved.length&&<span> · Checking…</span>}</summary>
  <div className="agent-skills-body"><p className="agent-helper">{kind==='run'?'Reusable steps for this run. Preview or select without starting work.':'Save suggestions only. They remain unchecked in Agent setup until explicitly selected.'}</p>
  {suggested.length>0&&<div className="agent-skill-suggestions"><p>Suggested by this preset; select explicitly below.</p><ul>{suggested.map(ref=>{const match=catalog.skills.find(skill=>skill.id===ref.id);return <li key={ref.id}>{match?.name||names.current.get(ref.id)||ref.id} · r{ref.revision}{!match?' — Unavailable':match.revision!==ref.revision?` — Updated version r${match.revision} available`:''}</li>;})}</ul></div>}
  {catalog.loading&&<p role="status">Loading skills…</p>}
  {catalog.error&&<p role="status" className="agent-helper">{catalog.error}</p>}
  {unresolved.length>0&&<p id={errorId} className="agent-skill-warning" role="status">{kind==='run'?'Review updated or unavailable skills before starting. Your goal and selections are still here.':'Some saved suggestions are unavailable or updated. Keep them, remove them or explicitly choose the current version.'}</p>}
  <ul className="agent-skill-list">{catalog.skills.map(skill=>{
   const selected=value.find(choice=>choice.id===skill.id),stale=!!selected&&!isCurrentSkillChoice(selected,catalog.skills,kind==='run'),expanded=preview===skill.id;
   return <li key={skill.id}><div className="agent-skill-row"><label><input type="checkbox" aria-label={kind==='run'?`Use ${skill.name} for this run`:`Suggest ${skill.name}`} aria-describedby={stale?errorId:undefined} checked={!!selected} disabled={disabled||(!selected&&value.length>=3)} onChange={event=>event.target.checked?onChange([...value,currentChoice(skill)]):remove(skill.id)}/><span><strong>{skill.name}</strong><small>{skill.purpose}</small></span></label><button type="button" className="agent-link" aria-expanded={expanded} disabled={disabled} onClick={()=>setPreview(expanded?null:skill.id)}>{stale?`Review update for ${skill.name}`:`Preview ${skill.name}`}</button></div>
    {stale&&<p className="agent-helper">Selected r{selected.revision}; current r{skill.revision}. Nothing has been replaced.</p>}
    {expanded&&<><Preview skill={skill}/>{stale&&<button type="button" className="agent-secondary" disabled={disabled} onClick={()=>update(skill)}>Use updated {skill.name}</button>}</>}
   </li>;
  })}{value.filter(choice=>!catalog.skills.some(skill=>skill.id===choice.id)).map(choice=><li key={choice.id} className="agent-skill-missing"><span>{names.current.get(choice.id)||choice.id} · r{choice.revision} — Unavailable</span><button type="button" className="agent-link" disabled={disabled} onClick={()=>remove(choice.id)}>Remove unavailable {names.current.get(choice.id)||choice.id}</button></li>)}</ul>
  {!catalog.loading&&!catalog.error&&!catalog.skills.length&&!value.length&&<p className="agent-helper">No skills are available from the desktop catalog.</p>}
  <button type="button" className="agent-link" disabled={disabled||catalog.loading} onClick={catalog.refresh}>Refresh skills</button>
  </div>
 </details>;
}
export function SuggestedSkillPreview({references,catalog}:{references:AgentSkillRef[];catalog:AgentSkillCatalog}) {
 const [preview,setPreview]=useState<string|null>(null);
 if(!references.length)return null;
 return <section className="agent-skill-suggestions" aria-label="Suggested skills"><h4>Suggested skills</h4><p className="agent-helper">Suggestions only. Choose skills explicitly in Agent setup.</p><ul>{references.map(ref=>{const skill=catalog.skills.find(item=>item.id===ref.id),available=skill?.revision===ref.revision;return <li key={ref.id}><span>{skill?.name||ref.id} · r{ref.revision}{!available?' — Unavailable or updated':''}</span>{skill&&<><button type="button" className="agent-link" onClick={()=>setPreview(preview===ref.id?null:ref.id)}>Preview suggested {skill.name}</button>{preview===ref.id&&<Preview skill={skill}/>}</>}</li>;})}</ul></section>;
}
export function RequestedSkillReceipt({receipt}:{receipt:AgentRunSkillReceipt}) {
 return <section className="agent-requested-skills" aria-label="Requested skills"><h4>Requested skills</h4><p className="agent-helper">Requested means supplied at Start; it does not prove the model followed each procedure. Later catalog changes do not change this saved text.</p>{receipt.skills.map(skill=><details key={skill.id}><summary>{skill.name} · r{skill.revision}</summary><Preview skill={skill}/></details>)}</section>;
}
