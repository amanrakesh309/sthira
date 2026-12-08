import {forwardRef, useEffect, useImperativeHandle, useRef, useState} from 'react';
import {createPortal} from 'react-dom';
import {invoke} from '@tauri-apps/api/core';
import {Mic, Square, X} from 'lucide-react';
import {isTauri} from '../api/ipc';
import {encodeBytes} from '../api/pageMedia';
import {decodeSpeechFile} from '../editor/speechAudio';
import {recordMicrophone, type MicrophoneRecording} from '../editor/microphoneRecording';
import {SpeechSetup} from './SpeechSetup';

type Phase = 'idle' | 'ready' | 'starting' | 'recording' | 'transcribing' | 'stopping' | 'review' | 'audio' | 'error' | 'setup';
interface Status {dictationRuntime: boolean; dictationModel: boolean;}
const speechError = (reason: unknown) => reason instanceof Error ? reason.message : String(reason);
export interface FloatingDictationHandle {open: () => void;}
interface Props {returnFocus?: () => void; hideLauncher?: boolean; disabled: boolean; beforeStart: () => void; onActive: (active: boolean) => void; onInsert: (text: string) => void; onRecording?: (bytes: Uint8Array) => Promise<void>; panelTarget?: Element | null; destinationLabel?: string; regionLabel?: string;}

/** Page-owned presentation over the existing local capture/transcription APIs. */
export const FloatingDictation = forwardRef<FloatingDictationHandle, Props>(function FloatingDictation({returnFocus, hideLauncher, disabled, beforeStart, onActive, onInsert, onRecording, panelTarget, destinationLabel = 'this page', regionLabel = 'Page dictation'}, ref) {
  const [phase, setPhase] = useState<Phase>('idle');
  const [text, setText] = useState('');
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [insertionFailed, setInsertionFailed] = useState(false);
  const [setupOpen, setSetupOpen] = useState(false);
  const [hasAudio, setHasAudio] = useState(false);
  const alive = useRef(true), epoch = useRef(0), currentPhase = useRef<Phase>('idle');
  const capture = useRef<MicrophoneRecording | null>(null), abort = useRef<AbortController | null>(null);
  const wave = useRef<Uint8Array | null>(null), job = useRef<{id: string; cancelled: boolean} | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const mic = useRef<HTMLButtonElement>(null), panel = useRef<HTMLElement>(null);
  const previousPhase = useRef<Phase>('idle');
  const activeChanged = useRef(onActive); activeChanged.current = onActive;
  const current = (token: number) => alive.current && epoch.current === token;
  const change = (value: Phase) => { currentPhase.current = value; setPhase(value); };
  const release = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null; abort.current?.abort(); abort.current = null; capture.current = null;
  };
  const cancelJob = () => {
    const pending = job.current;
    if (pending) { pending.cancelled = true; void invoke('cmd_cancel_speech', {requestId: pending.id}).catch(() => {}); }
  };
  const discard = () => {
    epoch.current++; release(); cancelJob(); job.current = null; wave.current = null;
    setText(''); setError(''); setNotice(''); setInsertionFailed(false); setHasAudio(false); setSetupOpen(false); change('idle');
    activeChanged.current(false);
  };
  useEffect(() => {
    alive.current = true;
    return () => { alive.current = false; epoch.current++; release(); cancelJob(); activeChanged.current(false); };
  }, []);
  useEffect(() => {
    const previous = previousPhase.current; previousPhase.current = phase;
    if (phase === 'idle') { if (previous !== 'idle') { if (returnFocus) returnFocus(); else mic.current?.focus(); } return; }
    // Enter on an explicit action. Async results must not steal an editing caret.
    if (previous === 'idle' || document.activeElement === document.body) panel.current?.focus();
  }, [phase]);

  const ready = async (token: number) => {
    if (!isTauri) throw new Error('Dictation is available in the desktop app.');
    const status = await invoke<Status>('cmd_speech_status');
    if (!current(token)) return false;
    if (!status.dictationModel || !status.dictationRuntime) { setSetupOpen(true); change('setup'); return false; }
    return true;
  };
  const transcribe = async (bytes: Uint8Array, token: number) => {
    if (!current(token)) return;
    const pending = {id: crypto.randomUUID(), cancelled: false}; job.current = pending;
    setError(''); setNotice(''); change('transcribing');
    try {
      const value = await invoke<string>('cmd_transcribe', {requestId: pending.id, dataBase64: encodeBytes(bytes)});
      if (!current(token) || job.current !== pending || pending.cancelled) return;
      if (!value.trim()) throw new Error('No speech was recognized. Your page and review text are still here.');
      setText(value); change('review');
    } catch (reason) {
      if (current(token) && job.current === pending && !pending.cancelled) { setError(speechError(reason)); change('error'); }
    } finally {
      if (current(token) && job.current === pending) {
        job.current = null;
        if (pending.cancelled) { setNotice('Transcription stopped. Your audio and review text are still here.'); change('review'); }
      }
    }
  };
  const stopRecording = async () => {
    const recording = capture.current;
    if (!recording || currentPhase.current !== 'recording') return;
    capture.current = null;
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    const token = epoch.current; change('transcribing');
    try {
      const bytes = await recording.stop();
      if (!current(token)) return;
      wave.current = bytes; setHasAudio(true);
      await transcribe(bytes, token);
    } catch (reason) { if (current(token)) { setError(speechError(reason)); change('error'); } }
  };
  const start = async (record: boolean) => {
    if (disabled || !['idle', 'ready', 'error', 'review', 'setup', 'audio'].includes(currentPhase.current)) return;
    const token = ++epoch.current;
    try {
      activeChanged.current(true); change('starting'); beforeStart(); setError(''); setNotice('');
      if (!await ready(token) || !current(token)) return;
      if (!record) { change('ready'); return; }
      abort.current = new AbortController();
      await invoke('cmd_arm_microphone');
      if (!current(token)) return;
      const recording = await recordMicrophone(abort.current.signal);
      if (!current(token)) { release(); return; }
      capture.current = recording; change('recording');
      timer.current = setTimeout(() => void stopRecording(), 60_000);
    } catch (reason) { if (current(token)) { release(); setError(speechError(reason)); change('error'); } }
  };
  useImperativeHandle(ref, () => ({open: () => { void start(false); }}));
  const chooseAudio = async (file?: File) => {
    if (!file) return;
    const token = ++epoch.current; setError(''); setNotice(''); change('starting');
    try { const bytes = await decodeSpeechFile(file); if (current(token)) { wave.current = bytes; setHasAudio(true); change('audio'); } }
    catch (reason) { if (current(token)) { setError(speechError(reason)); change('error'); } }
  };
  const busy = ['starting', 'recording', 'transcribing', 'stopping'].includes(phase);
  const label = phase === 'starting' ? 'Preparing dictation…' : phase === 'recording' ? 'Recording locally · 1 minute limit' : phase === 'transcribing' ? 'Transcribing locally…' : phase === 'stopping' ? 'Stopping transcription…' : phase === 'setup' ? 'Set up local speech' : phase === 'audio' ? 'Audio ready to transcribe' : phase === 'ready' ? `Dictate into ${destinationLabel}` : 'Review before inserting';
  const reviewPanel = phase !== 'idle' && <section ref={panel} tabIndex={-1} role="region" aria-label={regionLabel} className={`floating-dictation-panel${busy ? ' is-busy' : ''}`} onKeyDown={event => { if (event.key === 'Escape') { event.stopPropagation(); event.preventDefault(); discard(); } }}>
      <header><div><span className="floating-dictation-label">Dictation</span><p role="status" aria-live="polite">{label}</p></div><button type="button" aria-label="Discard dictation" title="Discard dictation" onClick={discard}><X size={16}/><span>Discard</span></button></header>
      {phase === 'recording' && <button type="button" className="sthira-button-primary floating-dictation-stop" onClick={() => void stopRecording()}><Square size={16}/>Stop recording</button>}
      {(phase === 'transcribing' || phase === 'stopping') && <button type="button" className="sthira-button-secondary" disabled={phase === 'stopping'} onClick={() => { const pending = job.current; if (pending) { pending.cancelled = true; change('stopping'); void invoke('cmd_cancel_speech', {requestId: pending.id}).catch(reason => { if (job.current === pending) setError(speechError(reason)); }); } }}>Stop transcription</button>}
      {(!busy || phase === 'transcribing' || phase === 'stopping') && <div className="floating-dictation-content">
        {error && <p role="alert" className="page-media-error">{error}</p>}
        {notice && <p role="status" className="floating-dictation-notice">{notice}</p>}
        {insertionFailed && <button type="button" className="sthira-button-secondary floating-dictation-cursor" onClick={() => { try { beforeStart(); setInsertionFailed(false); setError(''); } catch (reason) { setError(speechError(reason)); } }}>Use current cursor</button>}
        {!busy && (setupOpen || phase === 'setup') && <SpeechSetup onChanged={() => { const token = epoch.current; void ready(token).then(ok => { if (ok && current(token)) { setSetupOpen(false); change('ready'); } }).catch(reason => { if (current(token)) setError(speechError(reason)); }); }}/>}
        {phase !== 'setup' && <label className="voice-transcript">Review transcript<textarea aria-label="Review transcript" rows={4} value={text} onChange={event => setText(event.target.value)} placeholder="Your words appear here after you stop."/></label>}
        {!busy && <details className="floating-dictation-more"><summary>Audio file & setup</summary><label className="sthira-button-secondary voice-file">Choose audio<input type="file" aria-label="Choose audio" accept="audio/*" onChange={event => { void chooseAudio(event.target.files?.[0]); event.target.value = ''; }}/></label><button type="button" className="sthira-button-secondary" onClick={() => setSetupOpen(value => !value)}>Speech setup</button>{hasAudio && onRecording && <button type="button" className="sthira-button-secondary" onClick={() => { const bytes = wave.current; if (!bytes) return; const token = epoch.current; change('starting'); void onRecording(bytes).then(() => { if (current(token)) discard(); }).catch(reason => { if (current(token)) { setError(speechError(reason)); change('error'); } }); }}>Insert audio recording</button>}<p>Choose a file, then transcribe it locally.</p></details>}
      </div>}
      {!busy && <footer>
        {(phase === 'ready' || phase === 'setup' || (!hasAudio && phase === 'error')) && <button type="button" className="sthira-button-secondary" onClick={() => void start(true)}>Start recording</button>}
        {hasAudio && <button type="button" className="sthira-button-secondary" onClick={() => { if (wave.current) void transcribe(wave.current, epoch.current); }}>{phase === 'audio' ? 'Transcribe audio' : 'Retry transcription'}</button>}

        <button type="button" className="sthira-button-primary" disabled={!text.trim()} onClick={() => { try { onInsert(text); discard(); } catch (reason) { setInsertionFailed(true); setError(speechError(reason)); } }}>Insert reviewed text</button>
      </footer>}
    </section>;
  return <div className="floating-dictation" data-open={phase !== 'idle'}>
    <button ref={mic} type="button" className="floating-dictation-mic" aria-label="Start dictation" title={isTauri ? `Dictate into ${destinationLabel}` : 'Dictation is available in the desktop app'} disabled={disabled || !isTauri} hidden={hideLauncher || phase !== 'idle'} onClick={() => void start(true)}><Mic size={20}/></button>
    {panelTarget ? createPortal(<div className="floating-dictation floating-dictation-inline">{reviewPanel}</div>, panelTarget) : reviewPanel}
  </div>;
});
