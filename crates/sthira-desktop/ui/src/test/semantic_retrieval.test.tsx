import {AgentTaskCenter} from '../components/AgentTaskCenter';
import {AgentTasksProvider} from '../context/AgentTasksContext';
import {render,screen,cleanup,waitFor} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {beforeEach,afterEach,it,expect,vi} from 'vitest';
import {SemanticSearchPanel} from '../components/SemanticSearchPanel';
import {invoke} from '@tauri-apps/api/core';
vi.mock('../api/ipc',()=>({isTauri:true}));
vi.mock('@tauri-apps/api/core',()=>({invoke:vi.fn()}));
const status={enabled:true,state:'ready',saved_pages:3,indexed_pages:2,stale_pages:1,chunks:2,run_id:'qa-run',updated_at:1,message:'Previous index ready.'};
beforeEach(()=>{vi.stubEnv('VITE_DEV_SEMANTIC_RETRIEVAL','1');vi.mocked(invoke).mockReset();});
afterEach(()=>{cleanup();vi.unstubAllEnvs();});
it('explains missing embeddings honestly while keyword search remains available',async()=>{
 vi.mocked(invoke).mockResolvedValue({...status,enabled:false,indexed_pages:0,message:'No compatible embedding service configured.'});render(<SemanticSearchPanel/>);
 expect(await screen.findByText(/No compatible embedding service configured/)).toBeVisible();expect(screen.getByRole('button',{name:'Rebuild semantic index'})).toBeDisabled();expect(screen.getByText(/Keyword Find stays model-free/)).toBeVisible();
});
it('keeps index rebuild recoverable and routes cancellation to its own request',async()=>{
 let reject!:(e:Error)=>void;vi.mocked(invoke).mockImplementation(async command=>{if(command==='cmd_rebuild_semantic_index')return new Promise((_resolve,r)=>{reject=r;});return status;});const user=userEvent.setup();render(<SemanticSearchPanel/>);await screen.findByText(/2 of 3 saved pages/);
 await user.click(screen.getByRole('button',{name:'Rebuild semantic index'}));await user.click(await screen.findByRole('button',{name:'Stop index rebuild'}));expect(invoke).toHaveBeenCalledWith('cmd_stop_semantic_index');reject(new Error('Embedding service offline'));await screen.findByRole('alert');expect(screen.getByRole('button',{name:'Rebuild semantic index'})).toBeEnabled();
});
it('does not expose the experimental panel without its development flag',()=>{vi.stubEnv('VITE_DEV_SEMANTIC_RETRIEVAL','');render(<SemanticSearchPanel/>);expect(screen.queryByText(/Semantic content matching/)).not.toBeInTheDocument();expect(invoke).not.toHaveBeenCalled();});

it('keeps the semantic panel absent in public beta even when the development flag is present',()=>{vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','1');render(<SemanticSearchPanel/>);expect(screen.queryByText(/Semantic content matching/)).not.toBeInTheDocument();expect(invoke).not.toHaveBeenCalled();});

it('routes index Stop and Retry through retrieval commands without opening an agent run',async()=>{
 const openRun=vi.fn();let task={id:'retrieval:index',kind:'retrieval',thread_id:'retrieval:index',parent_run_id:null,goal:'Rebuild semantic search index',project_id:null,document_id:null,model_name:'QA synthetic embedding',provider_name:'Local data',status:'running',error:null,updated_at:1,revision:1};
 vi.mocked(invoke).mockImplementation(async(command)=>{if(command==='cmd_list_agent_tasks')return [task];if(command==='cmd_stop_semantic_index'){task={...task,status:'cancelled',revision:2};return true;}if(command==='cmd_rebuild_semantic_index'){task={...task,status:'completed',revision:3};return status;}throw new Error('Unexpected command '+command);});
 const user=userEvent.setup();render(<AgentTasksProvider><AgentTaskCenter open onClose={()=>{}} onOpenRun={openRun} onOpenDocument={()=>{}}/></AgentTasksProvider>);
 await user.click(await screen.findByRole('button',{name:'Stop task'}));await user.click(await screen.findByRole('button',{name:'Retry index rebuild'}));expect(invoke).toHaveBeenCalledWith('cmd_stop_semantic_index');expect(invoke).toHaveBeenCalledWith('cmd_rebuild_semantic_index');expect(invoke).not.toHaveBeenCalledWith('cmd_cancel_agent_run',expect.anything());expect(openRun).not.toHaveBeenCalled();expect(screen.getByRole('button',{name:'Search status'})).toBeVisible();
});

it('keeps Stop usable when a retried index is running independently',async()=>{
 let task={id:'retrieval:index',kind:'retrieval',thread_id:'retrieval:index',parent_run_id:null,goal:'Rebuild semantic search index',project_id:null,document_id:null,model_name:'QA synthetic embedding',provider_name:'Local data',status:'failed',error:null,updated_at:1,revision:1};let complete!:(v:unknown)=>void;
 vi.mocked(invoke).mockImplementation(async(command)=>{if(command==='cmd_list_agent_tasks')return [task];if(command==='cmd_rebuild_semantic_index'){task={...task,status:'running',revision:2};window.dispatchEvent(new Event('sthira:agent-tasks-changed'));return new Promise(done=>{complete=done;});}return true;});
 const user=userEvent.setup();render(<AgentTasksProvider><AgentTaskCenter open onClose={()=>{}} onOpenRun={()=>{}} onOpenDocument={()=>{}}/></AgentTasksProvider>);await user.click(await screen.findByRole('button',{name:'Retry index rebuild'}));
 try{await waitFor(()=>expect(screen.getByRole('button',{name:'Stop task'})).toBeEnabled());}finally{complete(status);}
});
