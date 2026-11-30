import { pageSpeechText } from '../editor/speechAudio';
import { TextSelection } from '@tiptap/pm/state';
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { ImagePlus, FileAudio, Mic, Volume2, Square } from 'lucide-react';
import type { DocumentEditorHandle } from './DocumentEditor';
import { importMedia, mediaMarkdown } from '../api/pageMedia';
import { isPublicBeta } from '../releaseProfile';
import { VoiceDialog } from './VoiceDialog';
import '../styles/page-media.css';
export function PageMediaTools({ artifactId, getEditor, disabled, onReviewActive, isCurrent }: {artifactId:string;getEditor:()=>DocumentEditorHandle|null;disabled:boolean;onReviewActive:(value:boolean)=>void;isCurrent:()=>boolean}) {
  const [busy,setBusy]=useState(false),[error,setError]=useState(''),[voice,setVoice]=useState(false),[speaking,setSpeaking]=useState(false);
  const image=useRef<HTMLInputElement>(null),audio=useRef<HTMLInputElement>(null),alive=useRef(true),speech=useRef('');
  const current=useRef(isCurrent);current.current=isCurrent;
  const stopped=useRef(false);
  const insertion=useRef<ReturnType<typeof capture>|null>(null);
  function capture(){const editor=getEditor()?.getEditor();if(!editor||editor.isDestroyed||!editor.isEditable)throw new Error('Open an editable saved page first.');const doc=editor.state.doc,from=editor.state.selection.from,to=editor.state.selection.to;
    const ready=()=>{if(!alive.current||!current.current()||editor.isDestroyed||editor.state.doc!==doc||!editor.isEditable)throw new Error('The page changed. Your transcript or imported attachment was kept; choose the insertion point again.');return editor.chain().focus().setTextSelection({from,to});};
    return { markdown:(value:string)=>ready().insertContent(value,{contentType:'markdown'}).command(({tr})=>{
      const last=tr.doc.lastChild;
      if(last&&(last.type.name==='image'||last.type.name==='localAudio'||last.type.name==='codeBlock'&&last.attrs.language==='sthira-audio')){
        const end=tr.doc.content.size;tr.insert(end,tr.doc.type.schema.nodes.paragraph.create());tr.setSelection(TextSelection.create(tr.doc,end+1));
      }return true;
    }).run(),text:(value:string)=>ready().insertContent({type:'text',text:value}).run() };
  }
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;if(speech.current)void invoke('cmd_cancel_speech',{requestId:speech.current});};},[]);
  useEffect(()=>{onReviewActive(voice||busy);return()=>onReviewActive(false);},[voice,busy,onReviewActive]);
  const begin=(type:'image'|'audio')=>{try{insertion.current=capture();setError('');(type==='image'?image:audio).current?.click();}catch(e){setError(String(e));}};
  const add=async(bytes:Uint8Array,name:string,expected:'image'|'audio')=>{if(!insertion.current)throw new Error('Choose an insertion point first.');const target=insertion.current;const info=await importMedia(artifactId,bytes,expected);if(alive.current&&!target.markdown(mediaMarkdown(info,name)))throw new Error('The attachment could not be inserted. The original file was kept.');};
  const selected=async(file:File|undefined,expected:'image'|'audio')=>{if(!file)return;setBusy(true);setError('');try{if(file.size>20*1024*1024)throw new Error('Choose a media file up to 20 MiB.');await add(new Uint8Array(await file.arrayBuffer()),file.name,expected);}catch(e){if(alive.current)setError(String(e));}finally{if(alive.current)setBusy(false);}};
  const read=async()=>{setError('');stopped.current=false;const editor=getEditor()?.getEditor();if(!editor)return;const {from,to}=editor.state.selection;const text=pageSpeechText(editor.state.doc,from===to?0:from,from===to?editor.state.doc.content.size:to);const id=crypto.randomUUID();speech.current=id;setSpeaking(true);try{await invoke('cmd_read_aloud',{requestId:id,text});}catch(e){if(alive.current&&!stopped.current)setError(String(e));}finally{if(alive.current)setSpeaking(false);speech.current='';}};
  return <><div className="page-media-tools" role="group" aria-label="Page media and voice">
    <button type="button" disabled={disabled||busy} title="Add a local image, up to 10 MiB" onClick={()=>begin('image')}><ImagePlus size={16}/>Image</button>
    <button type="button" disabled={disabled||busy} title="Add local audio, up to 20 MiB" onClick={()=>begin('audio')}><FileAudio size={16}/>Audio</button>
    <input ref={image} type="file" accept="image/png,image/jpeg,image/webp,image/gif" aria-label="Choose image attachment" hidden onChange={e=>{void selected(e.target.files?.[0],'image');e.target.value='';}}/>
    <input ref={audio} type="file" accept=".wav,.mp3,.ogg,.webm,.m4a,audio/wav,audio/mpeg,audio/ogg,audio/webm,audio/mp4" aria-label="Choose audio attachment" hidden onChange={e=>{void selected(e.target.files?.[0],'audio');e.target.value='';}}/>
    {!isPublicBeta()&&<><button type="button" disabled={disabled||busy||speaking} onClick={()=>{try{insertion.current=capture();setVoice(true);}catch(e){setError(String(e));}}}><Mic size={16}/>Dictate</button>
    <button type="button" disabled={disabled||busy} onClick={()=>{if(speaking){stopped.current=true;void invoke('cmd_cancel_speech',{requestId:speech.current});}else void read();}}>{speaking?<Square size={16}/>:<Volume2 size={16}/>} {speaking?'Stop reading':'Read aloud'}</button></>}
    {busy&&<span role="status">Adding media…</span>}
  </div>{error&&<p role="alert" className="page-media-error">{error}</p>}
  {voice&&<VoiceDialog onClose={()=>setVoice(false)} onInsert={text=>{if(!insertion.current)throw new Error('Choose an insertion point first.');if(!insertion.current.text(text))throw new Error('The transcript could not be inserted. Your text is still open.');}} onRecording={bytes=>add(bytes,'Voice recording.wav','audio')}/>}
  </>;
}
