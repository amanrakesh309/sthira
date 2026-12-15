import {beforeEach,afterEach,it,expect,vi} from 'vitest';
import {createAgentRun} from '../api/workspaceAgent';
const invoke=vi.hoisted(()=>vi.fn());vi.mock('@tauri-apps/api/core',()=>({invoke}));
const goal={goal:'A bounded goal',project_id:null,workspace_memory:false,model_id:'model-a'};
beforeEach(()=>{invoke.mockReset().mockResolvedValue({id:'run-a'});});afterEach(()=>vi.unstubAllEnvs());
it('passes explicit skill version and digest to native Start while omitting empty selections',async()=>{
 const selection=[{id:'evidence-map',expectedRevision:1,expectedContentDigest:'a'.repeat(64)}];
 await (createAgentRun as (...args:any[])=>Promise<unknown>)(goal,[],false,undefined,selection);
 expect(invoke).toHaveBeenLastCalledWith('cmd_create_agent_run',{goal,toolConnectionIds:[],allowEdits:false,skillSelections:selection});
 await (createAgentRun as (...args:any[])=>Promise<unknown>)(goal,[],true,undefined,[]);
 expect(invoke).toHaveBeenLastCalledWith('cmd_create_agent_run',{goal,toolConnectionIds:[],allowEdits:true});
});
