import {createRef} from 'react';
import {act,fireEvent,render,screen,waitFor} from '@testing-library/react';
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
function page(legacy = true){
  const editor=createRef<DocumentEditorHandle>(),tools=createRef<PageMediaToolsHandle>();
  const view=render(<><DocumentEditor ref={editor} content={'# Draft\n\nKeep my original words.'} title="Draft" objectTypes={[]} onChange={vi.fn()} onBlur={vi.fn()} onOpenEntity={vi.fn()} onSlash={vi.fn()}/><PageMediaTools ref={tools} hideButton artifactId="qa" getEditor={()=>editor.current} disabled={false} onReviewActive={vi.fn()} isCurrent={()=>true}/></>);
  const box=screen.getByRole('textbox',{name:'Document content'});
  act(()=>richEditor(box).commands.setTextSelection(richEditor(box).state.doc.content.size-1));
  if (legacy) act(()=>tools.current!.openAudioTools());
  return {...view,editor,tools,box};
}
async function listen(){fireEvent.click(await screen.findByRole('button',{name:'Start recording'}));await screen.findByRole('button',{name:'Stop recording'});act(()=>processor.onaudioprocess?.({inputBuffer:{getChannelData:()=>new Float32Array(16000).fill(.2)}}));}
async function transcribe(){await listen();fireEvent.click(screen.getByRole('button',{name:'Stop recording'}));await screen.findByRole('button',{name:'Stop transcription'});}
it('shows the mic on a page without opening a modal or starting capture',()=>{
  page(false);expect(screen.getByRole('button',{name:'Start dictation'})).toBeEnabled();expect(screen.queryByRole('dialog')).not.toBeInTheDocument();expect(getUserMedia).not.toHaveBeenCalled();expect(invoke).not.toHaveBeenCalled();
});
it('automatically transcribes on Stop and inserts only the explicitly reviewed words with undo',async()=>{
  const {box}=page();await transcribe();expect(trackStop).toHaveBeenCalledOnce();expect(contextClose).toHaveBeenCalledOnce();expect(screen.queryByRole('button',{name:'Transcribe locally'})).not.toBeInTheDocument();
  await act(async()=>finish('Recognized speech.'));expect(screen.getByLabelText('Review transcript')).toHaveValue('Recognized speech.');expect(box).toHaveTextContent('Keep my original words.');expect(box).not.toHaveTextContent('Recognized speech.');
  fireEvent.change(screen.getByLabelText('Review transcript'),{target:{value:' Reviewed speech.'}});fireEvent.click(screen.getByRole('button',{name:'Insert reviewed text'}));
  expect(box).toHaveTextContent('Keep my original words. Reviewed speech.');act(()=>richEditor(box).commands.undo());expect(box).not.toHaveTextContent('Reviewed speech.');expect(box).toHaveTextContent('Keep my original words.');
});
it('discards a recording, releases the device and retains the page',async()=>{
  const {box}=page();await listen();fireEvent.click(screen.getByRole('button',{name:'Discard dictation'}));expect(screen.getByRole('button',{name:'Start dictation'})).toBeEnabled();expect(trackStop).toHaveBeenCalledOnce();expect(contextClose).toHaveBeenCalledOnce();expect(box).toHaveTextContent('Keep my original words.');expect(invoke.mock.calls.some(([name])=>name==='cmd_transcribe')).toBe(false);
});
it('releases a microphone that becomes available after the user discarded the pending permission request',async()=>{
  let allow!:(value:MediaStream)=>void;getUserMedia.mockImplementationOnce(()=>new Promise(resolve=>{allow=resolve;}));const {box}=page();fireEvent.click(await screen.findByRole('button',{name:'Start recording'}));await waitFor(()=>expect(allow).toBeTypeOf('function'));fireEvent.click(screen.getByRole('button',{name:'Discard dictation'}));await act(async()=>allow(stream));expect(trackStop).toHaveBeenCalledOnce();expect(screen.queryByRole('button',{name:'Stop recording'})).not.toBeInTheDocument();expect(box).toHaveTextContent('Keep my original words.');
});
it('ignores a late successful transcript after Stop and retains manual corrections',async()=>{
  const {box}=page();await transcribe();fireEvent.change(screen.getByLabelText('Review transcript'),{target:{value:'My retained correction.'}});fireEvent.click(screen.getByRole('button',{name:'Stop transcription'}));await act(async()=>finish('Late text that must not replace my correction.'));expect(screen.getByLabelText('Review transcript')).toHaveValue('My retained correction.');expect(screen.queryByRole('alert')).not.toBeInTheDocument();expect(screen.getByText(/Transcription stopped/)).toHaveAttribute('role','status');expect(box).not.toHaveTextContent('Late text');expect(screen.getByRole('button',{name:'Retry transcription'})).toBeEnabled();
});
it('ignores a transcript arriving after Discard or document unmount',async()=>{
  const {box,unmount}=page();await transcribe();fireEvent.click(screen.getByRole('button',{name:'Discard dictation'}));await act(async()=>finish('Discarded result.'));expect(box).not.toHaveTextContent('Discarded result.');expect(screen.queryByLabelText('Review transcript')).not.toBeInTheDocument();unmount();
});
it('keeps reviewed text through a failed retry and allows explicit recovery',async()=>{
  const {box}=page();await transcribe();fireEvent.change(screen.getByLabelText('Review transcript'),{target:{value:'Keep my reviewed draft.'}});await act(async()=>fail(new Error('QA model is unavailable')));expect(screen.getByRole('alert')).toHaveTextContent('QA model is unavailable');expect(screen.getByLabelText('Review transcript')).toHaveValue('Keep my reviewed draft.');fireEvent.click(screen.getByRole('button',{name:'Retry transcription'}));await screen.findByRole('button',{name:'Stop transcription'});await act(async()=>finish('Recovered transcript.'));expect(screen.getByLabelText('Review transcript')).toHaveValue('Recovered transcript.');expect(box).toHaveTextContent('Keep my original words.');expect(box).not.toHaveTextContent('Recovered transcript.');
});
it('refuses stale insertion after newer page edits and keeps both drafts available',async()=>{
  const {box}=page();await transcribe();setEditorMarkdown(box,'Newer owner page draft.');await act(async()=>finish('Retained speech draft.'));fireEvent.click(screen.getByRole('button',{name:'Insert reviewed text'}));expect(screen.getByRole('alert')).toHaveTextContent('The page changed');expect(box).toHaveTextContent('Newer owner page draft.');expect(box).not.toHaveTextContent('Retained speech draft.');expect(screen.getByLabelText('Review transcript')).toHaveValue('Retained speech draft.');
});
it('shows missing setup without recording, downloading or granting microphone access',async()=>{
  invoke.mockImplementation(async command=>command==='cmd_speech_status'?{dictationRuntime:true,dictationModel:false}:command==='cmd_speech_pack_status'?{installed:false,downloading:false,downloadedBytes:0,totalBytes:147964211,modelName:'base.en'}:undefined);page();await screen.findByRole('button',{name:'Download English pack'});expect(getUserMedia).not.toHaveBeenCalled();expect(invoke.mock.calls.some(([name])=>name==='cmd_arm_microphone'||name==='cmd_install_speech_pack')).toBe(false);
});
it('uses Escape within the inline control to release capture and restore the mic focus',async()=>{
  page();await listen();fireEvent.keyDown(screen.getByRole('region',{name:'Page dictation'}),{key:'Escape'});expect(trackStop).toHaveBeenCalledOnce();expect(screen.getByRole('button',{name:'Start dictation'})).toHaveFocus();
});
it.each(['beta','production','flag off'])('excludes the floating experiment in %s',mode=>{
  if(mode==='beta')vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','1');if(mode==='production')vi.stubEnv('DEV',false);if(mode==='flag off')vi.stubEnv('VITE_DEV_FLOATING_DICTATION','');page(false);expect(screen.queryByRole('button',{name:'Start dictation'})).not.toBeInTheDocument();expect(getUserMedia).not.toHaveBeenCalled();
});

it('recaptures a new insertion point only after the owner explicitly chooses Use current cursor',async()=>{
  const {box}=page();await transcribe();setEditorMarkdown(box,'Newer owner draft.');await act(async()=>finish(' Retained speech.'));fireEvent.click(screen.getByRole('button',{name:'Insert reviewed text'}));expect(screen.getByRole('alert')).toHaveTextContent('The page changed');
  fireEvent.click(screen.getByRole('button',{name:'Use current cursor'}));expect(box).not.toHaveTextContent('Retained speech.');fireEvent.click(screen.getByRole('button',{name:'Insert reviewed text'}));expect(box).toHaveTextContent('Newer owner draft. Retained speech.');
});
it('automatically stops at the recording limit and transcribes only once',async()=>{
  vi.useFakeTimers();page();await act(async()=>{});await act(async()=>{fireEvent.click(screen.getByRole('button',{name:'Start recording'}));});act(()=>processor.onaudioprocess?.({inputBuffer:{getChannelData:()=>new Float32Array(16000).fill(.2)}}));await act(async()=>vi.advanceTimersByTimeAsync(60000));expect(screen.getByRole('button',{name:'Stop transcription'})).toBeEnabled();expect(trackStop).toHaveBeenCalledOnce();await act(async()=>finish('Bounded recording.'));expect(screen.getByLabelText('Review transcript')).toHaveValue('Bounded recording.');expect(invoke.mock.calls.filter(([name])=>name==='cmd_transcribe')).toHaveLength(1);
});
it('does not move focus from newer page typing when transcription finishes',async()=>{
  const {box}=page();await transcribe();act(()=>box.focus());expect(box).toHaveFocus();await act(async()=>finish('Retained review.'));expect(box).toHaveFocus();
});

it('cancels a pending transcription when its document unmounts and ignores the late result',async()=>{
  const {unmount}=page();await transcribe();unmount();await act(async()=>finish('An old page result.'));expect(screen.queryByText('An old page result.')).not.toBeInTheDocument();expect(invoke.mock.calls.some(([name])=>name==='cmd_cancel_speech')).toBe(true);
});
