import {useId,useRef,useState} from 'react';
import {BookOpen,ChevronDown,ArrowDown} from 'lucide-react';
import {agentPresets} from '../data/agentPresets';
interface Props {goal:string;onUse:(goal:string,allowEdits:boolean)=>void;disabled:boolean}
export function AgentPresetLibrary({goal,onUse,disabled}:Props){
 const [open,setOpen]=useState(false),[selected,setSelected]=useState<string|null>(null),[confirm,setConfirm]=useState(false),[error,setError]=useState('');
 const id=useId(),trigger=useRef<HTMLButtonElement>(null),preview=useRef<HTMLElement>(null);
 const preset=agentPresets.find(item=>item.id===selected);
 const apply=(append=false)=>{if(!preset)return;const instructions=`${preset.name}\n\n${preset.instructions}`;const text=append?`${goal}\n\n${instructions}`:instructions;if(text.length>8000){setError('This would exceed the 8,000-character goal limit. Your draft is unchanged.');return;}onUse(text,preset.allowEdits);setConfirm(false);setError('');setOpen(false);trigger.current?.focus();};
 return <section className="agent-presets" aria-label="Agent presets">
  <div className="agent-preset-intro"><div><h2>Start with a focus</h2><p>Choose a preset, then review your goal, model and sources.</p></div><button ref={trigger} type="button" className="agent-secondary" disabled={disabled} aria-expanded={open} aria-controls={id} onClick={()=>{setOpen(value=>!value);setConfirm(false);setError('');}}><BookOpen size={15} aria-hidden="true"/> {open?'Close presets':'Browse presets'}<ChevronDown size={14} aria-hidden="true"/></button></div>
  {open&&<div id={id} className="agent-preset-browser">
   <ul className="agent-preset-grid" aria-label="Available presets">{agentPresets.map(item=><li key={item.id}><button type="button" disabled={disabled} aria-pressed={selected===item.id} onClick={()=>{setSelected(item.id);setConfirm(false);setError('');}}><strong>{item.name}</strong><span>{item.purpose}</span></button></li>)}</ul>
   {preset&&<section ref={preview} className="agent-preset-preview" aria-label={`${preset.name} preview`}><p className="agent-eyebrow">Preset preview</p><h3>{preset.name}</h3><p>{preset.outcome}</p><p className="agent-helper">{preset.allowEdits?'Needs change proposals. Enable that choice explicitly below.':'Read-only review. Reads saved evidence and returns a response.'}</p><dl><dt>Example request</dt><dd>{preset.exampleInput}</dd><dt>Illustrative result</dt><dd>{preset.exampleOutput}</dd></dl><details><summary>Instructions to customize</summary><p>{preset.instructions}</p></details>{preset.needs&&<p className="agent-helper">{preset.needs}</p>}<p className="agent-helper">Review the goal, model, sources and permission choice below. Read-only presets narrow the selected mode; other presets never enable proposals for you. Web and external tools need proposal mode and your explicit grants. Start working runs it; changes still need your review.</p>
   {error&&<p role="alert" className="agent-error">{error}</p>}
   {confirm?<div role="group" aria-label="Keep your unsent goal" className="agent-preset-confirm"><p>You have an unsent goal. Keep its words and append these instructions, or explicitly replace it.</p><div className="agent-form-actions"><button type="button" className="agent-primary" disabled={disabled} onClick={()=>apply(true)}>Append instructions</button><button type="button" className="agent-secondary" disabled={disabled} onClick={()=>apply()}>Replace goal</button><button type="button" className="agent-secondary" onClick={()=>{setConfirm(false);setError('');}}>Cancel</button></div></div>:<button type="button" className="agent-primary" disabled={disabled} onClick={()=>goal.trim()?setConfirm(true):apply()}><ArrowDown size={14} aria-hidden="true"/> Use this preset</button>}
   </section>}
  </div>}
 </section>;
}
