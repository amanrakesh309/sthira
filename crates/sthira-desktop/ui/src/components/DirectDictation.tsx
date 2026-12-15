import {forwardRef, useEffect, useImperativeHandle, useRef, useState} from 'react';
import {createPortal} from 'react-dom';
import {invoke} from '@tauri-apps/api/core';
import {LoaderCircle, Mic, Square, X} from 'lucide-react';
import {isTauri} from '../api/ipc';
import {encodeBytes} from '../api/pageMedia';
import {recordMicrophone, type MicrophoneRecording} from '../editor/microphoneRecording';
import {SpeechSetup} from './SpeechSetup';

type Phase = 'idle' | 'starting' | 'recording' | 'transcribing' | 'stopping' | 'error' | 'recovery' | 'setup';
interface Props {
  disabled: boolean;
  feedbackTarget?: Element | null;
  destinationLabel?: string;
  beforeStart: () => void;
  onActive: (active: boolean) => void;
  onInsert: (text: string) => void;
}
const message = (error: unknown) => error instanceof Error ? error.message : String(error);

export interface DirectDictationHandle {start: () => void; focus: () => void;}

/** Shared direct input over the existing bounded local capture and speech APIs. */
export const DirectDictation = forwardRef<DirectDictationHandle, Props>(function DirectDictation({disabled, feedbackTarget, destinationLabel = 'your draft', beforeStart, onActive, onInsert}, ref) {
  const [phase, setPhase] = useState<Phase>('idle');
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [recovered, setRecovered] = useState('');
  const [levels, setLevels] = useState<number[]>(Array(16).fill(0));
  const alive = useRef(true), epoch = useRef(0), currentPhase = useRef<Phase>('idle');
  const abort = useRef<AbortController | null>(null), capture = useRef<MicrophoneRecording | null>(null);
  const wave = useRef<Uint8Array | null>(null), job = useRef<{id: string; cancelled: boolean} | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const callbacks = useRef({beforeStart, onActive, onInsert}); callbacks.current = {beforeStart, onActive, onInsert};
  const current = (token: number) => alive.current && token === epoch.current;
  const change = (value: Phase) => { currentPhase.current = value; setPhase(value); };
  const release = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null; abort.current?.abort(); abort.current = null; capture.current = null;
  };
  const cancelJob = () => {
    if (job.current) { job.current.cancelled = true; void invoke('cmd_cancel_speech', {requestId: job.current.id}).catch(() => {}); }
  };
  const reset = () => {
    wave.current = null; job.current = null; setError(''); setNotice(''); setRecovered(''); setLevels(Array(16).fill(0));
    change('idle'); callbacks.current.onActive(false);
  };
  const mic = useRef<HTMLButtonElement>(null);
  const cancel = () => { ++epoch.current; release(); cancelJob(); reset(); mic.current?.focus(); };
  useEffect(() => {
    alive.current = true;
    return () => { alive.current = false; ++epoch.current; release(); cancelJob(); callbacks.current.onActive(false); };
  }, []);

  const transcribe = async (bytes: Uint8Array, token: number) => {
    if (!current(token)) return;
    const pending = {id: crypto.randomUUID(), cancelled: false}; job.current = pending;
    setError(''); setNotice(''); change('transcribing');
    try {
      const text = await invoke<string>('cmd_transcribe', {requestId: pending.id, dataBase64: encodeBytes(bytes)});
      if (!current(token) || job.current !== pending || pending.cancelled) return;
      if (!text.trim()) throw new Error('No speech was recognized. Your draft is unchanged.');
      try { callbacks.current.onInsert(text); reset(); }
      catch (reason) { setRecovered(text); setError(message(reason)); change('recovery'); }
    } catch (reason) {
      if (current(token) && job.current === pending && !pending.cancelled) { setError(message(reason)); change('error'); }
    } finally {
      if (current(token) && job.current === pending) {
        job.current = null;
        if (pending.cancelled) { setNotice('Transcription stopped. Retry this recording or cancel. Your draft is unchanged.'); change('error'); }
      }
    }
  };
  const stop = async () => {
    const recording = capture.current;
    if (!recording || currentPhase.current !== 'recording') return;
    capture.current = null; if (timer.current) clearTimeout(timer.current); timer.current = null;
    const token = epoch.current; change('transcribing');
    try {
      const bytes = await recording.stop();
      if (!current(token)) return;
      wave.current = bytes; await transcribe(bytes, token);
    } catch (reason) { if (current(token)) { release(); setError(message(reason)); change('error'); } }
  };
  const start = async () => {
    if (disabled || !isTauri || !['idle', 'error', 'setup'].includes(currentPhase.current)) return;
    const token = ++epoch.current;
    callbacks.current.onActive(true); change('starting'); setError(''); setNotice('');
    try {
      callbacks.current.beforeStart();
      const status = await invoke<{dictationRuntime: boolean; dictationModel: boolean}>('cmd_speech_status');
      if (!current(token)) return;
      if (!status.dictationRuntime || !status.dictationModel) { change('setup'); return; }
      const controller = new AbortController(); abort.current = controller;
      await invoke('cmd_arm_microphone'); if (!current(token)) return;
      const recording = await recordMicrophone(controller.signal, level => {
        if (current(token) && currentPhase.current === 'recording') setLevels(previous => [...previous.slice(1), level]);
      });
      if (!current(token)) { controller.abort(); return; }
      capture.current = recording; change('recording');
      timer.current = setTimeout(() => void stop(), 60_000);
    } catch (reason) { if (current(token)) { release(); setError(message(reason)); change('error'); } }
  };
  useImperativeHandle(ref, () => ({start: () => { void start(); }, focus: () => mic.current?.focus()}));
  const stopTranscription = () => {
    const pending = job.current;
    if (!pending || pending.cancelled) return;
    pending.cancelled = true; change('stopping');
    void invoke('cmd_cancel_speech', {requestId: pending.id}).catch(reason => { if (job.current === pending) setError(message(reason)); });
  };
  const active = phase !== 'idle';
  const busy = ['starting', 'transcribing', 'stopping'].includes(phase);
  const name = phase === 'recording' ? 'Stop recording' : phase === 'transcribing' || phase === 'stopping' ? 'Stop transcription' : 'Start dictation';
  const status = phase === 'recording' ? 'Recording locally · 1 minute limit' : phase === 'starting' ? 'Preparing microphone…' : phase === 'transcribing' ? 'Transcribing locally…' : phase === 'stopping' ? 'Stopping transcription…' : '';
  const escape = (event: React.KeyboardEvent) => { if (event.key === 'Escape' && active) { event.preventDefault(); event.stopPropagation(); cancel(); } };
  const feedback = active && <div className="home-dictation-feedback-content" onKeyDown={escape}>
    {error && <p role="alert">{error}</p>}
    {notice && <p role="status">{notice}</p>}
    {phase === 'setup' && <SpeechSetup onChanged={() => { setNotice('Speech setup updated. Click the mic when you are ready.'); }}/>}
    {phase === 'recovery' && <><label className="home-dictation-recovered">Recovered transcript<textarea aria-label="Recovered transcript" rows={2} value={recovered} onChange={event => setRecovered(event.target.value)}/></label><button type="button" className="sthira-button-secondary" disabled={!recovered.trim()} onClick={() => { try { callbacks.current.beforeStart(); callbacks.current.onInsert(recovered); reset(); } catch (reason) { setError(message(reason)); } }}>Add at current cursor</button></>}
    {phase === 'error' && wave.current && <button type="button" className="sthira-button-secondary" onClick={() => { if (wave.current) void transcribe(wave.current, epoch.current); }}>Retry dictation</button>}
  </div>;
  return <>
    <div className="home-dictation-control" onKeyDown={escape}>
      {phase === 'recording' && <div className="home-dictation-wave" role="meter" aria-label="Microphone input level" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(levels.at(-1)! * 100)}>{levels.map((level, index) => <span key={index} aria-hidden="true" style={{transform: `scaleY(${Math.max(.08, Math.min(1, level * 6))})`}}/>)}</div>}
      {status && <span className="sr-only" role="status">{status}</span>}
      <button ref={mic} type="button" className={`home-dictation-mic${active ? ' is-active' : ''}`} aria-label={name} title={status || (isTauri ? `Dictate into ${destinationLabel}` : 'Dictation is available in the desktop app')} disabled={(disabled && phase !== 'recording' && phase !== 'transcribing') || !isTauri || phase === 'starting' || phase === 'stopping' || phase === 'recovery'} onClick={() => { if (phase === 'recording') void stop(); else if (phase === 'transcribing') stopTranscription(); else void start(); }}>{busy ? <LoaderCircle size={18} aria-hidden="true" className="home-dictation-processing"/> : phase === 'recording' ? <Square size={16} fill="currentColor" aria-hidden="true"/> : <Mic size={19} aria-hidden="true"/>}</button>
      {active && <button type="button" className="home-dictation-cancel" aria-label="Cancel dictation" title="Cancel dictation" onClick={cancel}><X size={16} aria-hidden="true"/></button>}
    </div>
    {feedbackTarget ? createPortal(feedback, feedbackTarget) : feedback}
  </>;
});
