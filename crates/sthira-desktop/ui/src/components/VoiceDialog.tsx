import { SpeechSetup } from './SpeechSetup';
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { X, Mic, Square } from 'lucide-react';
import { encodeBytes } from '../api/pageMedia';
import { decodeSpeechFile } from '../editor/speechAudio';
import {recordMicrophone} from '../editor/microphoneRecording';
interface Status { dictationRuntime:boolean; dictationModel:boolean }
/** Reviewable speech input; the host decides where explicitly inserted text goes. */
export function VoiceDialog({ onClose,onInsert,onRecording,destinationLabel='this page' }: {onClose:()=>void;onInsert:(text:string)=>void;onRecording?:(bytes:Uint8Array)=>Promise<void>;destinationLabel?:string}) {
  const [status,setStatus]=useState<Status|null>(null),[setupOpen,setSetupOpen]=useState(false),[error,setError]=useState(''),[recording,setRecording]=useState(false),[wave,setWave]=useState<Uint8Array|null>(null),[text,setText]=useState(''),[busy,setBusy]=useState(false);
  const dialog=useRef<HTMLDialogElement>(null), alive=useRef(true), request=useRef(''), stopRecording=useRef<(()=>Promise<Uint8Array>)|null>(null), timer=useRef<ReturnType<typeof setTimeout>|null>(null);
  const stopped=useRef(false);
  const captureAbort=useRef<AbortController|null>(null);
  const refresh=(collapseIfReady=false)=>{void invoke<Status>('cmd_speech_status').then(v=>{if(!alive.current)return;setStatus(v);if(!v.dictationModel||!v.dictationRuntime)setSetupOpen(true);else if(collapseIfReady)setSetupOpen(false);}).catch(e=>{if(alive.current)setError(String(e));});};
  useEffect(()=>{alive.current=true;const previous=document.activeElement as HTMLElement|null;dialog.current?.showModal();refresh();return()=>{alive.current=false;if(timer.current)clearTimeout(timer.current);captureAbort.current?.abort();if(request.current)void invoke('cmd_cancel_speech',{requestId:request.current}).catch(()=>{});previous?.focus();};},[]);
  const stop=async()=>{if(timer.current)clearTimeout(timer.current);const finish=stopRecording.current;stopRecording.current=null;if(!finish)return;try{const bytes=await finish();if(alive.current)setWave(bytes);}finally{if(alive.current)setRecording(false);}};
  const start=async()=>{setError('');setBusy(true);const controller=new AbortController();captureAbort.current=controller;try{
    await invoke('cmd_arm_microphone');if(!alive.current||controller.signal.aborted)return;
    const capture=await recordMicrophone(controller.signal);
    if(!alive.current){controller.abort();return;}
    stopRecording.current=capture.stop;setRecording(true);setWave(null);timer.current=setTimeout(()=>{void stop().catch(e=>setError(String(e)));},60_000);
  }catch(e){controller.abort();if(alive.current)setError(`Microphone could not start: ${String(e)}`);}finally{if(alive.current)setBusy(false);}};
  const transcribe=async()=>{if(!wave)return;stopped.current=false;setBusy(true);setError('');const id=crypto.randomUUID();request.current=id;try{const value=await invoke<string>('cmd_transcribe',{requestId:id,dataBase64:encodeBytes(wave)});if(alive.current&&request.current===id)setText(value);}catch(e){if(alive.current&&!stopped.current)setError(String(e));}finally{if(alive.current)setBusy(false);request.current='';}};
  return <dialog aria-modal="true" ref={dialog} className="voice-dialog" aria-labelledby="voice-title" onCancel={e=>{e.preventDefault();onClose();}}>
    <header><div><h2 id="voice-title">Dictation</h2><p>Record locally, review the words, then insert them into {destinationLabel}.</p></div><button type="button" aria-label="Close dictation" onClick={onClose}><X size={18}/></button></header>
    <div className="voice-dialog-body">
      <details className="voice-setup" open={setupOpen} onToggle={e=>setSetupOpen(e.currentTarget.open)}><summary>Offline speech setup</summary><SpeechSetup disabled={busy||recording} onChanged={()=>refresh(true)} /></details>
      <div className="voice-actions"><button type="button" className="sthira-button-secondary" disabled={busy} onClick={()=>{void(recording?stop():start()).catch(e=>setError(String(e)));}}>{recording?<Square size={16}/>:<Mic size={16}/>} {recording?'Stop recording':'Start recording'}</button><label className="sthira-button-secondary voice-file">Choose audio<input type="file" accept="audio/*" disabled={busy||recording} onChange={e=>{const file=e.target.files?.[0];if(file){setBusy(true);setError('');void decodeSpeechFile(file).then(value=>{if(alive.current)setWave(value);}).catch(err=>{if(alive.current)setError(String(err));}).finally(()=>{if(alive.current)setBusy(false);});}e.target.value='';}}/></label></div>
      <p role="status">{recording?'Microphone on. Recording stops after one minute.':wave?'Audio ready on this device.':'The microphone starts only when you choose Start recording.'}</p>
      <div className="voice-actions"><button type="button" className="sthira-button-secondary" disabled={!wave||busy||recording||!status?.dictationRuntime||!status?.dictationModel} onClick={()=>void transcribe()}>Transcribe locally</button>{busy&&request.current&&<button type="button" className="sthira-button-secondary" onClick={()=>{stopped.current=true;void invoke('cmd_cancel_speech',{requestId:request.current});}}>Stop transcription</button>}{onRecording&&<button type="button" className="sthira-button-secondary" disabled={!wave||busy||recording} onClick={()=>{if(wave){setBusy(true);void onRecording(wave).then(()=>{if(alive.current)onClose();}).catch(e=>{if(alive.current)setError(String(e));}).finally(()=>{if(alive.current)setBusy(false);});}}}>Insert audio recording</button>}</div>
      {error&&<p className="page-media-error" role="alert">{error}</p>}
      <label className="voice-transcript">Review transcript<textarea aria-label="Review transcript" rows={7} value={text} onChange={e=>setText(e.target.value)} placeholder="Your transcript will appear here. You can correct it before insertion."/></label>
    </div><footer><button type="button" className="sthira-button-secondary" onClick={onClose}>Cancel</button><button type="button" className="sthira-button-primary" disabled={!text.trim()||busy||recording} onClick={()=>{try{onInsert(text);onClose();}catch(e){setError(String(e));}}}>Insert reviewed text</button></footer>
  </dialog>;
}
