import {agentPresetsEnabled} from '../data/agentPresets';
import {cleanup,render,screen,within} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {afterEach,expect,it,vi} from 'vitest';
import {useState} from 'react';
import {AgentPresetLibrary} from '../components/AgentPresetLibrary';
function Harness({initial=''}:{initial?:string}){const [goal,setGoal]=useState(initial);return <><AgentPresetLibrary goal={goal} onUse={setGoal} disabled={false}/><textarea aria-label="Existing agent goal" value={goal} onChange={e=>setGoal(e.target.value)}/><output>Project: Reading journal · Web off · Model: My local model</output></>;}
afterEach(()=>{cleanup();vi.unstubAllEnvs();});
it('previews a preset before filling the existing setup without starting work',async()=>{
 const user=userEvent.setup();render(<Harness/>);await user.click(screen.getByRole('button',{name:'Browse presets'}));
 await user.click(screen.getByRole('button',{name:/Weekly project review/}));
 expect(screen.getByRole('textbox',{name:'Existing agent goal'})).toHaveValue('');
 expect(screen.getByText(/Observed progress, open questions and three next steps/)).toBeInTheDocument();
 await user.click(screen.getByRole('button',{name:'Use this preset'}));
 expect((screen.getByRole('textbox',{name:'Existing agent goal'}) as HTMLTextAreaElement).value).toContain('Do not invent completed work');
 expect(screen.getByText(/Project: Reading journal · Web off/)).toBeInTheDocument();
 expect(screen.queryByRole('button',{name:/Start working/})).not.toBeInTheDocument();
});
it('requires an explicit choice before replacing an unsent goal and can append instead',async()=>{
 const user=userEvent.setup();render(<Harness initial="OWNER DRAFT: my reading question"/>);
 await user.click(screen.getByRole('button',{name:'Browse presets'}));await user.click(screen.getByRole('button',{name:/Learning partner/}));await user.click(screen.getByRole('button',{name:'Use this preset'}));
 expect(screen.getByRole('textbox',{name:'Existing agent goal'})).toHaveValue('OWNER DRAFT: my reading question');
 const confirmation=screen.getByRole('group',{name:'Keep your unsent goal'});await user.click(within(confirmation).getByRole('button',{name:'Append instructions'}));
 expect((screen.getByRole('textbox',{name:'Existing agent goal'}) as HTMLTextAreaElement).value).toMatch(/^OWNER DRAFT: my reading question\n\n/);
});
it('can back out of replacing a goal and keeps oversized drafts intact',async()=>{
 const user=userEvent.setup();render(<Harness initial={'A'.repeat(7950)}/>);await user.click(screen.getByRole('button',{name:'Browse presets'}));await user.click(screen.getByRole('button',{name:/Research companion/}));await user.click(screen.getByRole('button',{name:'Use this preset'}));await user.click(screen.getByRole('button',{name:'Append instructions'}));expect(screen.getByRole('alert')).toHaveTextContent('8,000');expect(screen.getByRole('textbox',{name:'Existing agent goal'})).toHaveValue('A'.repeat(7950));
});

it('requires an explicit development flag and stays off in production and public beta',()=>{
 vi.stubEnv('DEV',true);vi.stubEnv('VITE_DEV_AGENT_PRESETS','');expect(agentPresetsEnabled()).toBe(false);
 vi.stubEnv('VITE_DEV_AGENT_PRESETS','1');expect(agentPresetsEnabled()).toBe(true);
 vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','1');expect(agentPresetsEnabled()).toBe(false);
 vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');vi.stubEnv('DEV',false);expect(agentPresetsEnabled()).toBe(false);
});
