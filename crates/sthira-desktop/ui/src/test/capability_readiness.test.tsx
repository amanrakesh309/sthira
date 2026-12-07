import {afterEach,beforeEach,it,expect,vi} from 'vitest';
import {render,screen,fireEvent,cleanup,waitFor} from '@testing-library/react';
import {CapabilityReadiness} from '../components/CapabilityReadiness';
import type {ProviderEntry} from '../types/sthira';
const api=vi.hoisted(()=>({checkModelCapability:vi.fn(),checkEmbeddingCapability:vi.fn(),cancelCapabilityCheck:vi.fn(),speechReadiness:vi.fn()}));
vi.mock('../api/capabilityReadiness',()=>api);
vi.mock('../api/ipc',()=>({isTauri:true,openAIAppDownload:vi.fn()}));
const providers=[{id:'qa',display_name:'QA service',base_url:'http://localhost:8000/v1',provider_type:'openai_compatible',is_enabled:true,models:[{id:'qa:model',provider_id:'qa',model_identifier:'model',display_name:'Text model',is_enabled:true,is_default:true,supports_structured_output:true}]}] as ProviderEntry[];
beforeEach(()=>{vi.stubEnv('DEV',true);vi.stubEnv('VITE_DEV_CAPABILITY_SETUP','1');vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','0');vi.clearAllMocks();api.cancelCapabilityCheck.mockResolvedValue(undefined);api.speechReadiness.mockResolvedValue({dictationRuntime:true,dictationModel:false});});
afterEach(()=>{cleanup();vi.unstubAllEnvs();});
it('separates readiness and runs nothing until an explicit action',async()=>{
 render(<CapabilityReadiness providers={providers}/>);
 for(const name of ['Generation','Agent actions','Embeddings','Speech input'])expect(screen.getByRole('heading',{name})).toBeInTheDocument();
 expect(api.checkModelCapability).not.toHaveBeenCalled();expect(api.checkEmbeddingCapability).not.toHaveBeenCalled();expect(api.speechReadiness).not.toHaveBeenCalled();
 fireEvent.change(screen.getByLabelText('Model to test'),{target:{value:'qa:model'}});api.checkModelCapability.mockResolvedValue({message:'Text response received.'});fireEvent.click(screen.getByRole('button',{name:'Test generation'}));expect(await screen.findByText('Text response received.')).toBeInTheDocument();expect(screen.getAllByText('Not checked').length).toBeGreaterThan(0);expect(api.checkModelCapability).toHaveBeenCalledWith('qa:model','generation',expect.stringMatching(/^capability-check:/));
});
it('ignores late replies after a changed selection and cancels the old check',async()=>{
 let resolve!:(value:unknown)=>void;api.checkModelCapability.mockImplementation(()=>new Promise(done=>{resolve=done;}));render(<CapabilityReadiness providers={providers}/>);fireEvent.change(screen.getByLabelText('Model to test'),{target:{value:'qa:model'}});fireEvent.click(screen.getByRole('button',{name:'Test structured actions'}));fireEvent.change(screen.getByLabelText('Model to test'),{target:{value:''}});await waitFor(()=>expect(api.cancelCapabilityCheck).toHaveBeenCalled());resolve({message:'Old success'});await new Promise(done=>setTimeout(done,0));expect(screen.queryByText('Old success')).not.toBeInTheDocument();
});
it('shows speech configuration separately and never claims a microphone check',async()=>{
 render(<CapabilityReadiness providers={providers}/>);fireEvent.click(screen.getByRole('button',{name:'Refresh speech readiness'}));expect(await screen.findByText(/Runtime available · Model not configured/)).toBeInTheDocument();expect(screen.getByText(/Microphone and transcription not verified/)).toBeInTheDocument();expect(api.checkModelCapability).not.toHaveBeenCalled();
});
it('hides the section in public beta',()=>{vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','1');render(<CapabilityReadiness providers={providers}/>);expect(screen.queryByRole('heading',{name:'Generation'})).not.toBeInTheDocument();});

it('invalidates a running result on vault reset and retains explicit unavailable states',async()=>{
 let resolve!:(value:unknown)=>void;api.checkModelCapability.mockImplementationOnce(()=>new Promise(done=>{resolve=done;}));render(<CapabilityReadiness providers={providers}/>);fireEvent.change(screen.getByLabelText('Model to test'),{target:{value:'qa:model'}});fireEvent.click(screen.getByRole('button',{name:'Test generation'}));fireEvent(window,new Event('sthira:vault-reset'));resolve({message:'Stale vault success'});await waitFor(()=>expect(api.cancelCapabilityCheck).toHaveBeenCalled());expect(screen.getByLabelText('Model to test')).toHaveValue('');expect(screen.queryByText('Stale vault success')).not.toBeInTheDocument();
});
it('keeps the selected setup after a failed probe without claiming other capabilities passed',async()=>{
 api.checkModelCapability.mockRejectedValueOnce(new Error('Service unavailable.'));render(<CapabilityReadiness providers={providers}/>);fireEvent.change(screen.getByLabelText('Model to test'),{target:{value:'qa:model'}});fireEvent.click(screen.getByRole('button',{name:'Test generation'}));expect(await screen.findByText(/Service unavailable/)).toBeInTheDocument();expect(screen.getByLabelText('Model to test')).toHaveValue('qa:model');expect(screen.queryByText('Passed this session')).not.toBeInTheDocument();
});

it('opens the dedicated existing Speech input setup rather than another workflow',()=>{
 const open=vi.fn();window.addEventListener('sthira:open-settings',open);render(<CapabilityReadiness providers={providers}/>);fireEvent.click(screen.getByRole('button',{name:'Speech setup'}));expect(open.mock.calls[0][0].detail).toBe('speech');window.removeEventListener('sthira:open-settings',open);
});
