import {createRef} from 'react';
import {act,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {DocumentEditor,type DocumentEditorHandle} from '../components/DocumentEditor';
import {PageMediaTools,type PageMediaToolsHandle} from '../components/PageMediaTools';
import {richEditor,setEditorMarkdown} from './editor-helpers';
const invoke=vi.hoisted(()=>vi.fn());
vi.mock('@tauri-apps/api/core',()=>({invoke}));
vi.mock('../api/ipc',async original=>({...await original<typeof import('../api/ipc')>(),isTauri:true}));
let finish:(text:string)=>void, fail:(reason:Error)=>void;
let getUserMedia=vi.fn<() => Promise<MediaStream>>();
let trackStop=vi.fn<() => void>(),contextClose=vi.fn<() => void>();
let processor:{onaudioprocess:((event:any)=>void)|null,connect:()=>void,disconnect:()=>void};
let stream:MediaStream;
class AudioFixture {
  sampleRate=16000;
  async resume(){}
  close(){contextClose();return Promise.resolve();}
  createMediaStreamSource(){return {connect:vi.fn(),disconnect:vi.fn()};}
  createScriptProcessor(){processor={onaudioprocess:null,connect:vi.fn(),disconnect:vi.fn()};return processor;}
  createGain(){return {gain:{value:1},connect:vi.fn(),disconnect:vi.fn()};}
  destination={};
}
beforeEach(()=>{
  vi.stubEnv('VITE_DEV_FLOATING_DICTATION','1');vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');
  trackStop=vi.fn<() => void>();contextClose=vi.fn<() => void>();stream={getTracks:()=>[{stop:trackStop}]} as unknown as MediaStream;
  getUserMedia=vi.fn(async()=>stream);Object.defineProperty(navigator,'mediaDevices',{configurable:true,value:{getUserMedia}});
  vi.stubGlobal('AudioContext',AudioFixture);
  invoke.mockReset();invoke.mockImplementation(async command=>{
    if(command==='cmd_speech_status')return {dictationRuntime:true,dictationModel:true};
    if(command==='cmd_speech_pack_status')return {installed:true,downloading:false,downloadedBytes:0,totalBytes:147964211,modelName:'base.en'};
    if(command==='cmd_transcribe')return new Promise<string>((resolve,reject)=>{finish=resolve;fail=reject;});
  });
});
afterEach(()=>{vi.useRealTimers();vi.unstubAllGlobals();vi.unstubAllEnvs();vi.restoreAllMocks();});
function page(disabled = false){
  const editor=createRef<DocumentEditorHandle>(),tools=createRef<PageMediaToolsHandle>();
  let current = true;
  const content=(unavailable:boolean)=><><DocumentEditor ref={editor} content={'# Draft\n\nKeep my original words.'} title="Draft" objectTypes={[]} onChange={vi.fn()} onBlur={vi.fn()} onOpenEntity={vi.fn()} onSlash={vi.fn()}/><PageMediaTools ref={tools} hideButton artifactId="qa" getEditor={()=>editor.current} disabled={unavailable} onReviewActive={vi.fn()} isCurrent={()=>current}/></>;
  const view=render(content(disabled));
  const box=screen.getByRole('textbox',{name:'Document content'});
  act(()=>richEditor(box).commands.setTextSelection(richEditor(box).state.doc.content.size-1));
  return {...view,editor,tools,box,setUnavailable:(value:boolean)=>view.rerender(content(value)),setCurrent:(value:boolean)=>{current=value;}};
}
async function listen(){fireEvent.click(screen.getByRole('button',{name:'Start dictation'}));await screen.findByRole('button',{name:'Stop recording'});act(()=>processor.onaudioprocess?.({inputBuffer:{getChannelData:()=>new Float32Array(16000).fill(.2)}}));}
async function transcribe(){await listen();fireEvent.click(screen.getByRole('button',{name:'Stop recording'}));await screen.findByRole('button',{name:'Stop transcription'});}
it('keeps a single persistent page mic for recording, Stop and automatic cursor insertion without a review window',async()=>{
  const {box}=page();const mic=screen.getByRole('button',{name:'Start dictation'});
  expect(screen.getAllByRole('button',{name:'Start dictation'})).toHaveLength(1);
  expect(getUserMedia).not.toHaveBeenCalled();
  fireEvent.click(mic);await screen.findByRole('button',{name:'Stop recording'});
  expect(screen.getByRole('button',{name:'Stop recording'})).toBe(mic);
  expect(screen.getByRole('meter',{name:'Microphone input level'})).toBeVisible();
  expect(screen.queryByRole('region',{name:'Page dictation'})).not.toBeInTheDocument();
  expect(screen.queryByLabelText('Review transcript')).not.toBeInTheDocument();
  act(()=>processor.onaudioprocess?.({inputBuffer:{getChannelData:()=>new Float32Array(16000).fill(.2)}}));
  fireEvent.click(mic);await screen.findByRole('button',{name:'Stop transcription'});
  await act(async()=>finish('Spoken addition.'));
  expect(box).toHaveTextContent('Keep my original words. Spoken addition.');
  expect(screen.getByRole('button',{name:'Start dictation'})).toBe(mic);
  expect(screen.queryByLabelText('Review transcript')).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Insert reviewed text'})).not.toBeInTheDocument();
  act(()=>richEditor(box).commands.undo());expect(box).toHaveTextContent('Keep my original words.');expect(box).not.toHaveTextContent('Spoken addition.');
});
it('adds direct speech after a selected range without replacing the selected owner words',async()=>{
  const {box}=page();const editor=richEditor(box);
  act(()=>editor.commands.setTextSelection({from:1,to:5}));await transcribe();await act(async()=>finish('voice'));
  expect(editor.state.doc.textContent).toBe('Keep voice my original words.');
});
it('keeps owner typing before and after speech in separate undo groups',async()=>{
  const {box}=page();const editor=richEditor(box);
  act(()=>editor.commands.insertContent(' Before.'));await transcribe();await act(async()=>finish('Speech.'));
  expect(box).toHaveTextContent('Keep my original words. Before. Speech.');
  act(()=>editor.commands.insertContent(' After.'));act(()=>editor.commands.undo());
  expect(box).toHaveTextContent('Keep my original words. Before. Speech.');expect(box).not.toHaveTextContent('After.');
  act(()=>editor.commands.undo());expect(box).toHaveTextContent('Keep my original words. Before.');expect(box).not.toHaveTextContent('Speech.');
});
it('retains the page on failure and retries the same audio without a second recording or Insert step',async()=>{
  const {box}=page();await transcribe();await act(async()=>fail(new Error('QA model unavailable')));
  expect(screen.getByRole('alert')).toHaveTextContent('QA model unavailable');expect(box).toHaveTextContent('Keep my original words.');
  fireEvent.click(screen.getByRole('button',{name:'Retry dictation'}));await screen.findByRole('button',{name:'Stop transcription'});await act(async()=>finish('Retry words.'));
  expect(box).toHaveTextContent('Keep my original words. Retry words.');expect(getUserMedia).toHaveBeenCalledOnce();
});
it('retains a stale transcript for explicit recovery without replacing a newer page draft',async()=>{
  const {box}=page();await transcribe();setEditorMarkdown(box,'Newer page draft.');await act(async()=>finish('Recovered speech.'));
  expect(box).toHaveTextContent('Newer page draft.');expect(box).not.toHaveTextContent('Recovered speech.');
  expect(screen.getByRole('alert')).toHaveTextContent('The page changed');expect(screen.getByLabelText('Recovered transcript')).toHaveValue('Recovered speech.');
  act(()=>richEditor(box).commands.setTextSelection(richEditor(box).state.doc.content.size-1));fireEvent.click(screen.getByRole('button',{name:'Add at current cursor'}));
  expect(box).toHaveTextContent('Newer page draft. Recovered speech.');
});
it('cancels an active page recording with the same inline control and preserves the page',async()=>{
  const {box}=page();await listen();fireEvent.click(screen.getByRole('button',{name:'Cancel dictation'}));
  expect(trackStop).toHaveBeenCalledOnce();expect(contextClose).toHaveBeenCalledOnce();expect(box).toHaveTextContent('Keep my original words.');
  expect(invoke.mock.calls.some(([name])=>name==='cmd_transcribe')).toBe(false);
});
it('uses Page actions Dictate to start the same direct mic without an intermediate Start window',async()=>{
  const {tools}=page();act(()=>tools.current?.openDictation());
  await screen.findByRole('button',{name:'Stop recording'});expect(getUserMedia).toHaveBeenCalledOnce();
  expect(screen.queryByRole('region',{name:'Page dictation'})).not.toBeInTheDocument();
});
it('keeps existing explicit audio-file tools on demand without a second idle mic',async()=>{
  const {tools}=page();expect(screen.getAllByRole('button',{name:'Start dictation'})).toHaveLength(1);
  act(()=>tools.current!.openAudioTools());
  expect(await screen.findByRole('region',{name:'Page dictation'})).toBeVisible();
  expect(screen.queryByRole('button',{name:'Start dictation'})).not.toBeInTheDocument();
  expect(screen.getByLabelText('Choose audio')).toBeInTheDocument();expect(getUserMedia).not.toHaveBeenCalled();
});

it('keeps Stop usable if the page becomes unavailable and retains the transcript instead of inserting',async()=>{
  const {box,setUnavailable}=page();await listen();setUnavailable(true);
  expect(screen.getByRole('button',{name:'Stop recording'})).toBeEnabled();fireEvent.click(screen.getByRole('button',{name:'Stop recording'}));await screen.findByRole('button',{name:'Stop transcription'});
  await act(async()=>finish('Keep this recovered speech.'));
  expect(box).toHaveTextContent('Keep my original words.');expect(box).not.toHaveTextContent('Keep this recovered speech.');expect(screen.getByLabelText('Recovered transcript')).toHaveValue('Keep this recovered speech.');
});
it('refuses direct insertion when the host page identity is no longer current',async()=>{
  const {box,setCurrent}=page();await transcribe();setCurrent(false);await act(async()=>finish('Old page words.'));
  expect(box).toHaveTextContent('Keep my original words.');expect(box).not.toHaveTextContent('Old page words.');expect(screen.getByLabelText('Recovered transcript')).toHaveValue('Old page words.');
});
it('does not insert a late response after Stop transcription and can retry the retained audio',async()=>{
  const {box}=page();await transcribe();fireEvent.click(screen.getByRole('button',{name:'Stop transcription'}));await act(async()=>finish('Late words.'));
  expect(box).not.toHaveTextContent('Late words.');expect(screen.getByRole('button',{name:'Retry dictation'})).toBeEnabled();
});
it('uses Escape on the direct Stop button to cancel and keep focus on the same mic',async()=>{
  const {box}=page();await listen();const stop=screen.getByRole('button',{name:'Stop recording'});stop.focus();fireEvent.keyDown(stop,{key:'Escape'});
  expect(trackStop).toHaveBeenCalledOnce();expect(screen.getByRole('button',{name:'Start dictation'})).toHaveFocus();expect(box).toHaveTextContent('Keep my original words.');
});
it('cancels a pending direct transcription on unmount without applying late speech',async()=>{
  const {unmount}=page();await transcribe();unmount();await act(async()=>finish('Old page speech.'));
  expect(invoke).toHaveBeenCalledWith('cmd_cancel_speech',expect.objectContaining({requestId:expect.any(String)}));expect(screen.queryByText('Old page speech.')).not.toBeInTheDocument();
});
