import {useEffect,useRef,useState} from 'react';
import type {ProviderEntry} from '../types/sthira';
import {capabilitySetupEnabled} from '../releaseProfile';
import {isTauri,openAIAppDownload} from '../api/ipc';
import {checkModelCapability,checkEmbeddingCapability,cancelCapabilityCheck,speechReadiness,type CapabilityCheck} from '../api/capabilityReadiness';

type Kind='generation'|'agent_actions'|'embeddings'|'speech';
type Observation={state:'Checking…'|'Passed this session'|'Failed'|'Configuration checked'|'Stopped';message:string;model?:string};
const names:Record<Kind,string>={generation:'Generation',agent_actions:'Agent actions',embeddings:'Embeddings',speech:'Speech input'};
export function CapabilityReadiness({providers}:{providers:ProviderEntry[]}){return capabilitySetupEnabled()?<ReadinessPanel providers={providers}/>:null;}
function ReadinessPanel({providers}:{providers:ProviderEntry[]}){
 const [selected,setSelected]=useState(''),[observations,setObservations]=useState<Partial<Record<Kind,Observation>>>({}),[busy,setBusy]=useState<Kind|null>(null),[guideError,setGuideError]=useState('');
 const epoch=useRef(0),alive=useRef(true),active=useRef(new Map<Kind,string>());
 const signature=JSON.stringify(providers);
 const invalidate=()=>{++epoch.current;for(const id of active.current.values())void cancelCapabilityCheck(id).catch(()=>{});active.current.clear();setBusy(null);setObservations({});};
 useEffect(()=>{alive.current=true;const reset=()=>{invalidate();setSelected('');};window.addEventListener('sthira:vault-reset',reset);return()=>{alive.current=false;++epoch.current;for(const id of active.current.values())void cancelCapabilityCheck(id).catch(()=>{});active.current.clear();window.removeEventListener('sthira:vault-reset',reset);};},[]);
 useEffect(()=>{invalidate();},[signature]);
 const available=providers.flatMap(provider=>provider.models.map(model=>({model,provider}))),choice=available.find(item=>item.model.id===selected),modelReady=!!choice?.model.is_enabled&&!!choice?.provider.is_enabled;
 const run=async(kind:Kind)=>{
  if(busy)return;const generation=epoch.current,id=`capability-check:${crypto.randomUUID()}`;active.current.set(kind,id);setBusy(kind);setObservations(current=>({...current,[kind]:{state:'Checking…',message:'Testing only this capability.'}}));
  try{
   let result:CapabilityCheck;
   if(kind==='speech'){const status=await speechReadiness();result={message:`Runtime ${status.dictationRuntime?'available':'unavailable'} · Model ${status.dictationModel?'configured':'not configured'}.`};}
   else result=kind==='embeddings'?await checkEmbeddingCapability(id):await checkModelCapability(selected,kind,id);
   if(alive.current&&generation===epoch.current)setObservations(current=>({...current,[kind]:{state:kind==='speech'?'Configuration checked':'Passed this session',message:result.message,model:[result.model_name,result.provider_name].filter(Boolean).join(' · ')}}));
  }catch(reason){if(alive.current&&generation===epoch.current)setObservations(current=>({...current,[kind]:{state:'Failed',message:String(reason)}}));}
  finally{if(active.current.get(kind)===id)active.current.delete(kind);if(alive.current&&generation===epoch.current)setBusy(null);}
 };
 const stop=()=>{const kind=busy;if(!kind)return;invalidate();setObservations({[kind]:{state:'Stopped',message:'Test again explicitly when ready.'}});};
 const download=async(app:'ollama'|'lmstudio')=>{try{await openAIAppDownload(app);}catch{setGuideError('Could not open the official download page. Use the link address in your browser.');}};
 return <section className="capability-readiness settings-provider-card" aria-labelledby="capability-readiness-title">
  <h4 id="capability-readiness-title">Check capabilities · Development</h4><p className="ai-helper">Each capability needs its own check. Tests use synthetic text, never your pages, and do not change defaults or enable workflows.</p>
  <label className="capability-model">Model to test<select value={selected} onChange={event=>{invalidate();setSelected(event.target.value);}}><option value="">Choose a saved model…</option>{available.map(({model,provider})=><option key={model.id} value={model.id}>{model.display_name} · {provider.display_name}{!model.is_enabled||!provider.is_enabled?' · Unavailable':''}</option>)}</select></label>
  {!isTauri&&<p>Capability checks require the desktop app. Browser preview does not simulate successful tests.</p>}
  <div className="capability-list">{(Object.keys(names) as Kind[]).map(kind=>{const observation=observations[kind],needsModel=kind==='generation'||kind==='agent_actions';return <article key={kind} aria-labelledby={`capability-${kind}`}><div><h5 id={`capability-${kind}`}>{names[kind]}</h5><p className="capability-status" role="status">{observation?.state||(needsModel&&selected&&!modelReady?'Unavailable':'Not checked')}</p></div>
   <p>{observation?.message||(kind==='generation'?'Receive a completed text response. This does not test Agent actions.':kind==='agent_actions'?'Validate a structured Sthira finish response. No tools are called. Catalog metadata alone is not a test.':kind==='embeddings'?'Test the explicitly configured development embedding model. Current support: local Ollama without authentication.':'Check the existing local runtime and model configuration without recording.')}</p>
   {observation?.model&&<p className="ai-helper">{observation.model}</p>}
   {kind==='speech'&&<p className="ai-helper">Microphone and transcription not verified.</p>}
   <div className="ai-actions"><button type="button" className="settings-btn-secondary" disabled={!isTauri||!!busy||(needsModel&&!modelReady)} onClick={()=>void run(kind)}>{kind==='generation'?'Test generation':kind==='agent_actions'?'Test structured actions':kind==='embeddings'?'Test embeddings':'Refresh speech readiness'}</button>{busy===kind&&<button type="button" className="settings-btn-secondary" onClick={stop}>Stop check</button>}{kind==='embeddings'&&<button type="button" className="settings-btn-secondary" onClick={()=>window.dispatchEvent(new CustomEvent('sthira:open-settings',{detail:'search'}))}>Search status</button>}{kind==='speech'&&<button type="button" className="settings-btn-secondary" onClick={()=>window.dispatchEvent(new CustomEvent('sthira:open-settings',{detail:'speech'}))}>Speech setup</button>}</div>
  </article>;})}</div>
  <p className="ai-helper">A passing probe checks compatibility, not research quality. Web search needs a working search service and an explicit run grant. A local model does not provide it automatically.</p>
  <details className="capability-guide"><summary>Get the required apps and models ready</summary><p>For text generation: install Ollama or LM Studio from its official page, choose and download a text model in that app, start its local API server, then use Sthira’s existing Add connection controls. Keep the server running during use.</p><p>Embeddings use a separate model and configuration. This development path needs a local Ollama embedding model, an explicit catalog ID and matching dimensions configured at startup. An LM Studio text connection alone does not enable it. Sthira does not download an embedding model or assume one from its name.</p><p>Speech input uses Sthira’s existing local Whisper runtime and English pack/local-file setup. Opening setup does not download or record. Capture and keyword Find work without any model.</p><div className="ai-actions"><a href="https://ollama.com/download" target="_blank" rel="noreferrer" onClick={event=>{event.preventDefault();void download('ollama');}}>Get Ollama</a><a href="https://lmstudio.ai/download" target="_blank" rel="noreferrer" onClick={event=>{event.preventDefault();void download('lmstudio');}}>Get LM Studio</a></div>{guideError&&<p role="alert">{guideError}</p>}</details>
 </section>;
}
