import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ProjectOutcomesDialog } from '../components/ProjectOutcomesDialog';
import type { OutcomeRun } from '../api/projectOutcomes';
const api = vi.hoisted(() => Object.fromEntries(['outcomeSources','prepareOutcome','getOutcome','outcomeHistory','generateOutcome','stopOutcome','editOutcome','saveOutcome','outcomeMarkdown','exportOutcome'].map(n => [n,vi.fn()])));
const settings = vi.hoisted(() => ({ getWorkflowSettings: vi.fn(), resolveWorkflowModel: vi.fn(), openWorkflowSettings: vi.fn() }));
vi.mock('../api/projectOutcomes', () => api);
vi.mock('../api/ipc', () => ({ isTauri: true, getProviderCatalog: async () => [{id:'qa',display_name:'Fixture provider',is_enabled:true,models:[{id:'qa:text',display_name:'Fixture model',is_enabled:true}]}] }));
vi.mock('../api/workflowSettings', () => settings);
// The rich editor itself has separate tests. This suite exercises orchestration and failure retention.
vi.mock('../components/DocumentEditor', () => ({ DocumentEditor: (p: {content:string;onChange:(s:string)=>void;disabled:boolean}) => <textarea aria-label="Rich draft test adapter" value={p.content} onChange={e=>p.onChange(e.target.value)} disabled={p.disabled} /> }));
vi.mock('../components/RichDocumentRenderer', () => ({ RichDocumentRenderer: (p: {content:string}) => <div>{p.content}</div> }));
const source = {id:'source',title:'Queue evidence',authorship:'user',version:4,content_hash:'hash',membership_revision:2,content_md:'I implemented the measured queue.'};
function run(status='prepared'):OutcomeRun {return {id:'run',status,revision:1,title:status==='prepared'?'':'Queue delivery',draft_md:status==='prepared'?'':'## Results\n\nMeasured outcome.',error:null,stale:null,artifact_id:null,input:{request:{request_id:'req',project_id:'project',source_ids:['source'],model_id:'qa:text',options:{kind:'technical_case_study',audience:'Engineering peers',length:'standard',tone:'clear',period_from:null,period_to:null}},project_name:'Queue',sources:[source],model:{id:'qa:text',name:'Fixture model',provider_name:'Fixture provider'}},result:status==='prepared'?null:{title:'Queue delivery',gaps:['Confirm long-term impact.'],sections:[{key:'results',paragraphs:[{text:'Measured outcome.',kind:'evidence',ownership:'team',evidence:[{source_id:'source',quote:source.content_md}]}]}]}};}
const close=vi.fn(), saved=vi.fn(), open=vi.fn();
beforeEach(()=>{
  Object.values(api).forEach(f=>f.mockReset());Object.values(settings).forEach(f=>f.mockReset());close.mockReset();saved.mockReset();open.mockReset();
  settings.getWorkflowSettings.mockResolvedValue({draft:{enabled:true}});settings.resolveWorkflowModel.mockReturnValue({id:'qa:text'});
  api.outcomeSources.mockResolvedValue([{...source,content_md:''}]);api.outcomeHistory.mockResolvedValue([]);api.prepareOutcome.mockResolvedValue(run());api.generateOutcome.mockResolvedValue(run('review'));api.getOutcome.mockResolvedValue({...run('saved'),artifact_id:'page'});api.stopOutcome.mockResolvedValue(run('cancelled'));
  api.editOutcome.mockImplementation(async(id,revision,title,body)=>({...run('review'),id,revision:revision+1,title,draft_md:body}));api.saveOutcome.mockResolvedValue({artifact_id:'page',mirror_warning:null});api.outcomeMarkdown.mockResolvedValue('# Outcome\n\nSources and generation');api.exportOutcome.mockResolvedValue('/qa/outcome.md');
  Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:vi.fn().mockResolvedValue(undefined)}});
});
async function ready(){const props={open:true,projectId:'project',projectName:'Queue',onClose:close,onSaved:saved,onOpenArtifact:open};const view=render(<ProjectOutcomesDialog {...props}/>);await screen.findByRole('checkbox',{name:/Queue evidence/});await waitFor(()=>expect(screen.queryByText(/Loading saved/)).not.toBeInTheDocument());return {...view,props};}
async function prepare(){fireEvent.click(screen.getByRole('checkbox',{name:/Queue evidence/}));fireEvent.click(screen.getByRole('button',{name:'Review sources & model'}));await screen.findByRole('button',{name:'Generate draft'});}
async function review(){await prepare();fireEvent.click(screen.getByRole('button',{name:'Generate draft'}));await screen.findByRole('button',{name:'Save as project page'});}
describe('guided outcomes with mocked native boundary',()=>{
  it('requires source review and a second explicit generation action; no publication before Save',async()=>{
    await ready();expect(screen.getByRole('button',{name:'Review sources & model'})).toBeDisabled();await prepare();expect(api.generateOutcome).not.toHaveBeenCalled();expect(screen.getByText(source.content_md)).toBeInTheDocument();expect(screen.getByRole('combobox',{name:'Inspect source snapshot'})).toHaveTextContent('v4');expect(api.saveOutcome).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('button',{name:'Generate draft'}));await screen.findByText('Confirm long-term impact.');expect(api.saveOutcome).not.toHaveBeenCalled();
  });
  it('moves focus to the exact selected source and provides a return to the draft',async()=>{
    HTMLElement.prototype.scrollIntoView=vi.fn();await ready();await review();fireEvent.click(screen.getByText('results'));fireEvent.click(screen.getByRole('button',{name:'Inspect Queue evidence'}));
    await waitFor(()=>expect(screen.getByRole('region',{name:'Saved source Queue evidence, version 4'})).toHaveFocus());fireEvent.click(screen.getByRole('button',{name:'Back to draft'}));expect(screen.getByRole('region',{name:'Outcome draft'})).toHaveFocus();
  });
  it('keeps review edits automatically without publishing a page',async()=>{
    await ready();await review();fireEvent.change(screen.getByRole('textbox',{name:'Rich draft test adapter'}),{target:{value:'Automatically retained review'}});
    await waitFor(()=>expect(api.editOutcome).toHaveBeenCalledWith('run',1,'Queue delivery','Automatically retained review'),{timeout:3000});expect(api.saveOutcome).not.toHaveBeenCalled();
  });
  it('flushes current title/body before saving and opens the resulting page',async()=>{
    await ready();await review();fireEvent.change(screen.getByRole('textbox',{name:'Outcome document title'}),{target:{value:'My reviewed outcome'}});fireEvent.change(screen.getByRole('textbox',{name:'Rich draft test adapter'}),{target:{value:'Edited review content.'}});fireEvent.click(screen.getByRole('button',{name:'Save as project page'}));await screen.findByText('Saved as an AI-authored page in this project.');expect(api.editOutcome).toHaveBeenCalledWith('run',1,'My reviewed outcome','Edited review content.');expect(api.saveOutcome).toHaveBeenCalledWith('run',2);expect(saved).toHaveBeenCalledOnce();fireEvent.click(screen.getByRole('button',{name:'Open saved page'}));expect(open).toHaveBeenCalledWith('page','project');
  });
  it('keeps typed edits and prevents close or publication after failed persistence',async()=>{
    api.editOutcome.mockRejectedValue('Disk is unavailable');await ready();await review();fireEvent.change(screen.getByRole('textbox',{name:'Rich draft test adapter'}),{target:{value:'Keep these local edits.'}});fireEvent.click(screen.getByRole('button',{name:'Save as project page'}));await screen.findByRole('alert');expect(api.saveOutcome).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('button',{name:'Close outcome'}));await waitFor(()=>expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t keep your review edits'));expect(close).not.toHaveBeenCalled();expect(screen.getByRole('textbox',{name:'Rich draft test adapter'})).toHaveValue('Keep these local edits.');
  });
  it('retains reviewed draft after failed final save and supports retry',async()=>{
    api.saveOutcome.mockRejectedValueOnce('Source changed; prepare a new review');await ready();await review();fireEvent.click(screen.getByRole('button',{name:'Save as project page'}));await screen.findByText('Source changed; prepare a new review');expect(screen.getByRole('textbox',{name:'Rich draft test adapter'})).toHaveValue(run('review').draft_md);expect(saved).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('button',{name:'Save as project page'}));await screen.findByRole('button',{name:'Open saved page'});expect(api.saveOutcome).toHaveBeenCalledTimes(2);
  });
  it('copies and exports only after flushing edits and reports native picker cancellation honestly',async()=>{
    await ready();await review();fireEvent.change(screen.getByRole('textbox',{name:'Rich draft test adapter'}),{target:{value:'Latest text'}});fireEvent.click(screen.getByRole('button',{name:'Copy Markdown'}));await screen.findByText('Markdown copied with source versions and attribution.');expect(api.editOutcome.mock.invocationCallOrder[0]).toBeLessThan(api.outcomeMarkdown.mock.invocationCallOrder[0]);expect(navigator.clipboard.writeText).toHaveBeenCalledWith('# Outcome\n\nSources and generation');api.exportOutcome.mockResolvedValue(null);fireEvent.click(screen.getByRole('button',{name:'Export Markdown'}));await waitFor(()=>expect(api.exportOutcome).toHaveBeenCalledOnce());expect(screen.queryByText(/Exported Markdown/)).not.toBeInTheDocument();
  });
  it('reuses the same sources for the other outcome and requires fresh review',async()=>{
    await ready();await review();fireEvent.click(screen.getByRole('button',{name:'Reuse sources for self-review'}));await screen.findByRole('button',{name:'Review sources & model'});expect(screen.getByRole('button',{name:/Performance self-review/})).toHaveAttribute('aria-pressed','true');expect(screen.getByRole('checkbox',{name:/Queue evidence/})).toBeChecked();fireEvent.click(screen.getByRole('button',{name:'Review sources & model'}));await waitFor(()=>expect(api.prepareOutcome).toHaveBeenCalledTimes(2));expect(api.prepareOutcome.mock.calls[1][0]).toMatchObject({source_ids:['source'],options:{kind:'performance_self_review'}});
  });
  it('cancels before closing and ignores a late generated draft',async()=>{
    let finish!:(v:OutcomeRun)=>void;api.generateOutcome.mockReturnValue(new Promise(resolve=>{finish=resolve;}));await ready();await prepare();fireEvent.click(screen.getByRole('button',{name:'Generate draft'}));fireEvent.click(await screen.findByRole('button',{name:'Stop & close'}));await waitFor(()=>expect(close).toHaveBeenCalledOnce());expect(api.stopOutcome).toHaveBeenCalledWith('run',false);await act(async()=>finish(run('review')));expect(screen.queryByRole('button',{name:'Save as project page'})).not.toBeInTheDocument();
  });
  it('keeps choices across workflow setup and resumes durable history',async()=>{
    settings.getWorkflowSettings.mockResolvedValue({draft:{enabled:false}});api.outcomeHistory.mockResolvedValue([{id:'run',kind:'technical_case_study',title:'Previous review',status:'review',created_at:1000}]);const view=await ready();fireEvent.click(screen.getByRole('checkbox',{name:/Queue evidence/}));fireEvent.click(screen.getByRole('button',{name:'Open workflow settings'}));await waitFor(()=>expect(settings.openWorkflowSettings).toHaveBeenCalledOnce());view.rerender(<ProjectOutcomesDialog {...view.props} open={false}/>);view.rerender(<ProjectOutcomesDialog {...view.props}/>);expect(await screen.findByRole('checkbox',{name:/Queue evidence/})).toBeChecked();api.getOutcome.mockResolvedValue(run('review'));fireEvent.click(screen.getByText('Recent outcomes (1)'));fireEvent.click(screen.getByRole('button',{name:/Previous review/}));await screen.findByRole('button',{name:'Save as project page'});expect(api.getOutcome).toHaveBeenCalledWith('run');
  });
  it('registers a before-leave guard that retains local text on failure',async()=>{
    const guard=vi.fn();render(<ProjectOutcomesDialog open projectId="project" projectName="Queue" onClose={close} onSaved={saved} onOpenArtifact={open} registerBeforeLeave={guard}/>);await screen.findByRole('checkbox',{name:/Queue evidence/});await review();api.editOutcome.mockRejectedValue('Write failed');fireEvent.change(screen.getByRole('textbox',{name:'Rich draft test adapter'}),{target:{value:'Local recovery'}});let allowed=true;await act(async()=>{allowed=await guard.mock.calls.filter(([fn])=>fn).slice(-1)[0][0]();});expect(allowed).toBe(false);expect(screen.getByRole('textbox',{name:'Rich draft test adapter'})).toHaveValue('Local recovery');
  });
});
