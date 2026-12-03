import { createRef } from 'react';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { DocumentEditor, type DocumentEditorHandle } from '../components/DocumentEditor';
import { PageMediaTools, type PageMediaToolsHandle } from '../components/PageMediaTools';
import { RichDocumentRenderer } from '../components/RichDocumentRenderer';
import { mediaId, mediaMarkdown, parseAudioBlock } from '../api/pageMedia';
import { pcmToWav } from '../editor/speechAudio';
const invoke=vi.hoisted(()=>vi.fn());
vi.mock('@tauri-apps/api/core',()=>({invoke}));
vi.mock('../api/ipc',async original=>({...await original<typeof import('../api/ipc')>(),isTauri:true}));
const id='a'.repeat(64)+'.png', audioId='b'.repeat(64)+'.wav';
const props={content:'# Test\n\nKeep this text.',title:'Test',objectTypes:[],onChange:vi.fn(),onBlur:vi.fn(),onOpenEntity:vi.fn(),onSlash:vi.fn()};
beforeEach(()=>{invoke.mockReset();props.onChange.mockClear();vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');URL.createObjectURL=vi.fn(()=> 'blob:qa-media');URL.revokeObjectURL=vi.fn();invoke.mockImplementation(async cmd=>cmd==='cmd_read_page_media'?{info:{id,mime:'image/png',kind:'image',bytes:12},dataBase64:btoa('fixture data')}:undefined);});
afterEach(()=>{vi.restoreAllMocks();vi.unstubAllEnvs();vi.unstubAllGlobals();});
it.each(['Linux','Macintosh'])('retains vault references through rich editing and a read-only reopen on %s',async platform=>{
  vi.spyOn(navigator,'userAgent','get').mockReturnValue(platform);
  vi.stubGlobal('Image', class {
    src=''; naturalWidth=320; naturalHeight=180;
    onload:(()=>void)|null=null; onerror:(()=>void)|null=null;
    constructor(){queueMicrotask(()=>this.onload?.());}
  });
  const ref=createRef<DocumentEditorHandle>();
  const p={...props,content:'# Test\n\n![Architecture](sthira-media:'+id+')'};
  const view=render(<DocumentEditor ref={ref} {...p}/>);
  if(platform==='Linux') expect(await screen.findByRole('group',{name:'Image: Architecture'})).toHaveStyle({backgroundImage:'url("blob:qa-media")'});
  else expect(await screen.findByRole('img',{name:'Architecture'})).toHaveAttribute('src','blob:qa-media');
  act(()=>{const ed=ref.current!.getEditor()!;ed.commands.insertContentAt(ed.state.doc.content.size,{type:'paragraph',content:[{type:'text',text:'After image.'}]});});
  const saved=props.onChange.mock.calls.at(-1)?.[0] as string;
  expect(saved).toContain('sthira-media:'+id);expect(saved).not.toContain('blob:');
  view.unmount();render(<RichDocumentRenderer content={saved}/>);
  expect(await screen.findByRole('img',{name:'Architecture'})).toHaveAttribute('src','blob:qa-media');
});
it('rejects a stale asynchronous import instead of replacing newer document text',async()=>{
  const ref=createRef<DocumentEditorHandle>(),tools=createRef<PageMediaToolsHandle>();let finish:(value:unknown)=>void=()=>{};
  invoke.mockImplementation(cmd=>cmd==='cmd_import_page_media'?new Promise(resolve=>{finish=resolve;}):Promise.resolve(undefined));
  render(<><DocumentEditor ref={ref} {...props}/><PageMediaTools ref={tools} artifactId="qa-page" getEditor={()=>ref.current} disabled={false} onReviewActive={vi.fn()} isCurrent={()=>true}/></>);
  act(()=>tools.current!.openAttachment('image'));
  const file=new File(['data'],'architecture.png',{type:'image/png'});Object.defineProperty(file,'arrayBuffer',{value:async()=>new Uint8Array([1,2,3]).buffer});
  fireEvent.change(screen.getByLabelText('Choose image attachment'),{target:{files:[file]}});
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith('cmd_import_page_media',expect.objectContaining({artifactId:'qa-page'})));
  act(()=>{const ed=ref.current!.getEditor()!;ed.commands.insertContentAt(ed.state.doc.content.size,' Newer unsaved words.');});
  await act(async()=>{finish({id,mime:'image/png',kind:'image',bytes:3});});
  expect(await screen.findByRole('alert')).toHaveTextContent('The page changed');
  expect(ref.current?.getEditor()?.getMarkdown()).toContain('Newer unsaved words');expect(ref.current?.getEditor()?.getMarkdown()).not.toContain('sthira-media:');
});
it('renders audio as a player while preserving the saved directive',async()=>{
  invoke.mockResolvedValue({info:{id:audioId,mime:'audio/wav',kind:'audio',bytes:44},dataBase64:btoa('fixture data')});
  const markdown=mediaMarkdown({id:audioId,mime:'audio/wav',kind:'audio',bytes:44},'Interview.wav');
  const ref=createRef<DocumentEditorHandle>();render(<DocumentEditor ref={ref} {...props} content={markdown}/>);
  expect(await screen.findByLabelText('Interview.wav')).toHaveAttribute('controls');
  expect(screen.getByRole('textbox',{name:'Document content'})).not.toHaveTextContent(audioId);
  const blocks:string[]=[];ref.current?.getEditor()?.state.doc.descendants(node=>{if(node.type.name==='localAudio'){expect(node.isAtom).toBe(true);blocks.push(node.type.name);}});expect(blocks).toHaveLength(1);
  expect(ref.current?.getEditor()?.getMarkdown()).toContain(audioId);expect(ref.current?.getEditor()?.getMarkdown()).toContain('sthira-audio');
});
it('keeps voice and separate attachment buttons out of the public-beta toolbar',()=>{
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','1');render(<PageMediaTools artifactId="qa" getEditor={()=>null} disabled={false} onReviewActive={vi.fn()} isCurrent={()=>true}/>);
  expect(screen.queryByRole('button',{name:'Image'})).not.toBeInTheDocument();expect(screen.queryByRole('button',{name:'Audio'})).not.toBeInTheDocument();expect(screen.queryByRole('button',{name:'Dictate'})).not.toBeInTheDocument();expect(screen.queryByRole('button',{name:'Read aloud'})).not.toBeInTheDocument();
});
it('rejects unsafe references and preserves literal labels without path or markup injection',()=>{
  expect(mediaId('sthira-media:../../key.json')).toBeNull();expect(mediaId('file:///tmp/audio.wav')).toBeNull();
  expect(parseAudioBlock(JSON.stringify({id:'../outside.wav',label:'Audio'}))).toBeNull();
  expect(mediaMarkdown({id,mime:'image/png',kind:'image',bytes:12},'x](javascript:alert(1))\n')).not.toContain('](javascript:');
});
it('encodes resampled mono PCM with the native dictation bounds',()=>{
  const wave=pcmToWav(new Float32Array(48_000).fill(.5),48_000),view=new DataView(wave.buffer);
  expect(wave.length).toBe(32_044);expect(view.getUint32(24,true)).toBe(16_000);expect(view.getUint16(22,true)).toBe(1);expect(view.getInt16(44,true)).toBeGreaterThan(16000);
  expect(()=>pcmToWav(new Float32Array(16_000*121),16_000)).toThrow('two minutes');expect(()=>pcmToWav(new Float32Array(1),0)).toThrow();
});
it('keeps an image when the next attachment is added at the new writing position',async()=>{
  const ref=createRef<DocumentEditorHandle>(),tools=createRef<PageMediaToolsHandle>();let calls=0;
  invoke.mockImplementation(async cmd=>cmd==='cmd_import_page_media'?(++calls===1?{id,mime:'image/png',kind:'image',bytes:3}:{id:audioId,mime:'audio/wav',kind:'audio',bytes:3}):{info:{id,mime:'image/png',kind:'image',bytes:12},dataBase64:btoa('fixture data')});
  render(<><DocumentEditor ref={ref} {...props}/><PageMediaTools ref={tools} artifactId="qa" getEditor={()=>ref.current} disabled={false} onReviewActive={vi.fn()} isCurrent={()=>true}/></>);
  act(()=>{const ed=ref.current!.getEditor()!;ed.commands.setTextSelection(ed.state.doc.content.size-1);});
  for(const kind of ['image','audio']){act(()=>tools.current!.openAttachment(kind as 'image'|'audio'));const file=new File(['data'],kind==='image'?'a.png':'a.wav');Object.defineProperty(file,'arrayBuffer',{value:async()=>new Uint8Array([1,2,3]).buffer});fireEvent.change(screen.getByLabelText(`Choose ${kind} attachment`),{target:{files:[file]}});await waitFor(()=>expect(screen.queryByText('Adding media…')).not.toBeInTheDocument());}
  expect(ref.current?.getEditor()?.getMarkdown()).toContain(id);expect(ref.current?.getEditor()?.getMarkdown()).toContain(audioId);expect(ref.current?.getEditor()?.state.doc.lastChild?.type.name).toBe('paragraph');
});
it('does not request microphone access until Start recording and retains the dialog on denial',async()=>{
  const descriptor=Object.getOwnPropertyDescriptor(HTMLDialogElement.prototype,'showModal');Object.defineProperty(HTMLDialogElement.prototype,'showModal',{configurable:true,value:function(this:HTMLDialogElement){this.setAttribute('open','');}});
  const getUserMedia=vi.fn().mockRejectedValue(new Error('Permission denied'));Object.defineProperty(navigator,'mediaDevices',{configurable:true,value:{getUserMedia}});
  invoke.mockImplementation(async cmd=>cmd==='cmd_speech_status'?{dictationRuntime:false,dictationModel:false}:undefined);
  const {VoiceDialog}=await import('../components/VoiceDialog');const user=userEvent.setup(),close=vi.fn();render(<VoiceDialog onClose={close} onInsert={vi.fn()} onRecording={vi.fn()}/>);
  expect(getUserMedia).not.toHaveBeenCalled();await user.click(screen.getByRole('button',{name:'Start recording'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('Microphone could not start');expect(screen.getByRole('button',{name:'Start recording'})).toBeEnabled();expect(close).not.toHaveBeenCalled();if(descriptor)Object.defineProperty(HTMLDialogElement.prototype,'showModal',descriptor);else Reflect.deleteProperty(HTMLDialogElement.prototype,'showModal');
});


it('rejects empty capture cleanly and cancels active dictation when closing dialog',async()=>{
  expect(()=>pcmToWav(new Float32Array(0),48_000)).toThrow('No audio was captured');
  const descriptor=Object.getOwnPropertyDescriptor(HTMLDialogElement.prototype,'showModal');
  Object.defineProperty(HTMLDialogElement.prototype,'showModal',{configurable:true,value:function(this:HTMLDialogElement){this.setAttribute('open','');}});
  let rejectTranscribe:(err:unknown)=>void=()=>{};
  invoke.mockImplementation(async cmd=>{
    if(cmd==='cmd_speech_status')return {dictationRuntime:true,dictationModel:true};
    if(cmd==='cmd_transcribe')return new Promise((_,rej)=>{rejectTranscribe=rej;});
    return undefined;
  });
  const {VoiceDialog}=await import('../components/VoiceDialog');
  const user=userEvent.setup(), close=vi.fn();
  const view=render(<VoiceDialog onClose={close} onInsert={vi.fn()} onRecording={vi.fn()}/>);
  expect(await screen.findByText(/built-in Whisper runtime/)).toBeInTheDocument();
  expect(screen.getByText(/Offline speech setup/).closest('details')).not.toHaveAttribute('open');
  const wav=pcmToWav(new Float32Array(16_000).fill(0.1),16_000);
  const file=new File([wav],'sample.wav',{type:'audio/wav'});
  Object.defineProperty(file,'arrayBuffer',{value:async()=>wav.buffer});
  const origAudioCtx=window.AudioContext;
  class FakeAudioContext {
    sampleRate=16_000;
    async decodeAudioData(){return {duration:1,length:16_000,numberOfChannels:1,sampleRate:16_000,getChannelData:()=>new Float32Array(16_000).fill(0.1)};}
    async close(){}
  }
  Object.defineProperty(window,'AudioContext',{configurable:true,value:FakeAudioContext});
  fireEvent.change(screen.getByLabelText('Choose audio'),{target:{files:[file]}});
  const transcribeBtn=await screen.findByRole('button',{name:'Transcribe locally'});
  await waitFor(()=>expect(transcribeBtn).toBeEnabled());
  await user.click(transcribeBtn);
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith('cmd_transcribe',expect.objectContaining({requestId:expect.any(String)})));
  view.unmount();
  expect(invoke).toHaveBeenCalledWith('cmd_cancel_speech',expect.objectContaining({requestId:expect.any(String)}));
  rejectTranscribe(new Error('Speech stopped'));
  Object.defineProperty(window,'AudioContext',{configurable:true,value:origAudioCtx});
  if(descriptor)Object.defineProperty(HTMLDialogElement.prototype,'showModal',descriptor);else Reflect.deleteProperty(HTMLDialogElement.prototype,'showModal');
});

it('offers dictation without read-aloud controls in development',()=>{
  render(<PageMediaTools artifactId="qa" getEditor={()=>null} disabled={false} onReviewActive={vi.fn()} isCurrent={()=>true}/>);
  expect(screen.getByRole('button',{name:'Dictate'})).toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Read aloud'})).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Stop reading'})).not.toBeInTheDocument();
});

it('returns reviewed speech to another input host only after explicit insertion',async()=>{
  const descriptor=Object.getOwnPropertyDescriptor(HTMLDialogElement.prototype,'showModal');
  const originalAudioContext=window.AudioContext;
  Object.defineProperty(HTMLDialogElement.prototype,'showModal',{configurable:true,value:function(this:HTMLDialogElement){this.setAttribute('open','');}});
  class AudioFixture {
    async decodeAudioData(){return {duration:1,length:16_000,numberOfChannels:1,sampleRate:16_000,getChannelData:()=>new Float32Array(16_000).fill(.1)};}
    async close(){}
  }
  Object.defineProperty(window,'AudioContext',{configurable:true,value:AudioFixture});
  invoke.mockImplementation(async command=>{
    if(command==='cmd_speech_status')return {dictationRuntime:true,dictationModel:true};
    if(command==='cmd_transcribe')return 'Recognized test request';
    return undefined;
  });
  try {
    const {VoiceDialog}=await import('../components/VoiceDialog');
    const insert=vi.fn(),close=vi.fn(),user=userEvent.setup();
    render(<VoiceDialog destinationLabel="your message" onClose={close} onInsert={insert}/>);
    expect(screen.getByText(/insert them into your message/)).toBeInTheDocument();
    expect(screen.queryByRole('button',{name:'Insert audio recording'})).not.toBeInTheDocument();
    const wave=pcmToWav(new Float32Array(16_000).fill(.1),16_000);
    const file=new File([wave],'speech.wav',{type:'audio/wav'});
    Object.defineProperty(file,'arrayBuffer',{value:async()=>wave.buffer});
    fireEvent.change(screen.getByLabelText('Choose audio'),{target:{files:[file]}});
    const transcribe=screen.getByRole('button',{name:'Transcribe locally'});
    await waitFor(()=>expect(transcribe).toBeEnabled());
    await user.click(transcribe);
    await waitFor(()=>expect(screen.getByLabelText('Review transcript')).toHaveValue('Recognized test request'));
    expect(insert).not.toHaveBeenCalled();expect(close).not.toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText('Review transcript'),{target:{value:'Reviewed test request'}});
    await user.click(screen.getByRole('button',{name:'Insert reviewed text'}));
    expect(insert).toHaveBeenCalledExactlyOnceWith('Reviewed test request');
    expect(close).toHaveBeenCalledOnce();
  } finally {
    Object.defineProperty(window,'AudioContext',{configurable:true,value:originalAudioContext});
    if(descriptor)Object.defineProperty(HTMLDialogElement.prototype,'showModal',descriptor);else Reflect.deleteProperty(HTMLDialogElement.prototype,'showModal');
  }
});
