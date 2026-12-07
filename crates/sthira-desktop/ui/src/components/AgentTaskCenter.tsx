import { goalTitle } from '../utils/goalTitle';
import {rebuildSemanticIndex,stopSemanticIndex,openSearchSettings} from '../api/semanticRetrieval';
import { retryPlanTask, stopPlanTask } from '../api/planTasks';
import { ContextInfo } from './ContextInfo';
import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { ListTodo, X, Square, ArrowUpRight } from 'lucide-react';
import { cancelAgentRun, isAgentActive, taskError, type AgentTask } from '../api/workspaceAgent';
import { useAgentTasks } from '../context/AgentTasksContext';
import { useDialogFocus } from '../hooks/useDialogFocus';
import { useOverlayExitGhost } from '../utils/motion';
import { isTauri } from '../api/ipc';
import '../styles/agent-tasks.css';
interface Props {open:boolean;onClose:()=>void;onOpenRun:(id:string)=>void;onOpenDocument:(id:string)=>void;onOpenProject?:(id:string)=>void}
const labels:Record<string,string>={queued:'Queued',running:'Working',review:'Ready for review',completed:'Finished',failed:'Stopped with an error',cancelled:'Stopped by you',interrupted:'Interrupted'};
export function AgentTaskCenter({open,onClose,onOpenRun,onOpenDocument,onOpenProject}:Props) {
  const {tasks,loading,error,refresh}=useAgentTasks();
  const [stopping,setStopping]=useState<string|null>(null),[actionError,setActionError]=useState('');
  const [retryingIndex,setRetryingIndex]=useState<string|null>(null);
  const epoch=useRef(0),alive=useRef(true);
  useEffect(()=>{alive.current=true;const reset=()=>{epoch.current++;setStopping(null);setRetryingIndex(null);setActionError('');};window.addEventListener('sthira:vault-reset',reset);return()=>{alive.current=false;epoch.current++;window.removeEventListener('sthira:vault-reset',reset);};},[]);
  const panel=useRef<HTMLDivElement>(null),close=useRef<HTMLButtonElement>(null);
  useDialogFocus(open,panel,onClose,{initialFocus:close});
  useOverlayExitGhost(open,panel,'drawer','agent-tasks-drawer');
  const stop=async(task:AgentTask)=>{if(stopping)return;setStopping(task.id);setActionError('');const run=epoch.current;try{if(task.kind==='retrieval')await stopSemanticIndex();else if(task.kind==='plan')await stopPlanTask(task.id);else await cancelAgentRun(task.id);refresh();}catch(e){if(alive.current&&run===epoch.current){setActionError(String(e));refresh();}}finally{if(alive.current&&run===epoch.current)setStopping(null);}};
  const retry=async(task:AgentTask)=>{
    if(task.kind==='retrieval'){
      if(retryingIndex)return;setRetryingIndex(task.id);setActionError('');const run=epoch.current;
      try{await rebuildSemanticIndex();refresh();}catch(e){if(alive.current&&run===epoch.current){setActionError(String(e));refresh();}}finally{if(alive.current&&run===epoch.current)setRetryingIndex(null);}return;
    }
    if(stopping)return;setStopping(task.id);setActionError('');const run=epoch.current;try{await retryPlanTask(task.id);refresh();}catch(e){if(alive.current&&run===epoch.current){setActionError(String(e));refresh();}}finally{if(alive.current&&run===epoch.current)setStopping(null);}
  };
  if(!open)return null;
  return createPortal(<div className="agent-tasks-layer sthira-motion-backdrop" onMouseDown={e=>{if(e.target===e.currentTarget)onClose();}}><div ref={panel} role="dialog" aria-modal="true" aria-labelledby="agent-tasks-title" className="agent-tasks-panel sthira-motion-drawer">
    <header><div className="context-info-heading"><h2 id="agent-tasks-title">Agent tasks</h2><ContextInfo title="agent tasks">Plan and agent tasks run while the desktop app is open. Stopped work stays here. Retry is explicit; Plan retries use the same draft and original model/template choices.</ContextInfo></div><button ref={close} type="button" aria-label="Close agent tasks" onClick={onClose}><X size={20}/></button></header>
    {!isTauri&&<p className="agent-tasks-help">Background tasks require the desktop app.</p>}
    {loading&&<p role="status">Loading saved tasks…</p>}
    {(error||actionError)&&<p role="alert" className="agent-tasks-error">{actionError||error} <button type="button" onClick={refresh}>Retry task loading</button></p>}
    {!loading&&!error&&!tasks.length&&<div className="agent-tasks-empty"><ListTodo size={26}/><h3>No tasks yet</h3><p>Start a Plan, an agent goal or a document message.</p></div>}
    <ul>{tasks.map(task=><li key={task.id}><div className="agent-task-status">{labels[task.status]||task.status} · {task.kind==='retrieval'?'Search index':task.kind==='plan'?'Plan':task.document_id?'Document':'Agent'}{task.kind==='plan'?` · Attempt ${task.attempt||1}`:task.parent_run_id?' · Follow-up':''}</div><h3>{goalTitle(task.goal)}</h3><p className="agent-task-origin">{task.kind==='retrieval'?'Saved personal pages':[task.project_id?(task.project_name||'Project unavailable'):null,task.document_id?(task.document_title||'Page unavailable'):null].filter(Boolean).join(' · ')||'Entire workspace'}</p>{goalTitle(task.goal)!==task.goal&&<details className="agent-task-goal"><summary>Full goal</summary><p>{task.goal}</p></details>}<p>{task.model_name} · {task.provider_name}</p>{task.error&&<p className="agent-tasks-error">{taskError(task)}</p>}<div className="agent-task-actions">{task.project_id&&task.project_name&&onOpenProject&&<button type="button" onClick={()=>onOpenProject(task.project_id!)}>Open project <ArrowUpRight size={14}/></button>}{task.kind==='retrieval'&&<><button type="button" onClick={()=>{onClose();openSearchSettings();}}>Search status</button>{['failed','cancelled','interrupted'].includes(task.status)&&<button type="button" disabled={!!retryingIndex} onClick={()=>void retry(task)}>Retry index rebuild</button>}</>}{task.kind!=='plan'&&task.kind!=='retrieval'&&<button type="button" onClick={()=>onOpenRun(task.id)}>View task <ArrowUpRight size={14}/></button>}{task.document_id&&<button type="button" onClick={()=>onOpenDocument(task.document_id!)}>{task.kind==='plan'?(task.status==='completed'?'Open plan':'Open draft'):'Open document'}</button>}{task.kind==='plan'&&['failed','cancelled','interrupted'].includes(task.status)&&<button type="button" disabled={!!stopping} onClick={()=>void retry(task)}>{stopping===task.id?'Retrying…':'Retry Plan'}</button>}{isAgentActive(task)&&<button type="button" disabled={!!stopping} onClick={()=>void stop(task)}><Square size={13}/>{stopping===task.id?'Stopping…':task.kind==='plan'?'Stop Plan':'Stop task'}</button>}</div>{task.kind==='plan'&&task.preview_md&&task.status!=='running'&&<details><summary>Generated text · draft unchanged</summary><p>Incomplete or unapplied output. Select and copy any useful text into your draft.</p><textarea readOnly aria-label="Generated Plan text" value={task.preview_md} rows={8}/></details>}</li>)}</ul>
    <footer>Recent tasks · up to 50 shown <button type="button" onClick={refresh}>Refresh tasks</button></footer>
  </div></div>,document.body);
}
