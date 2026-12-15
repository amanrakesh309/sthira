import { TextSelection } from '@tiptap/pm/state';
import { closeHistory } from '@tiptap/pm/history';
import { forwardRef, useEffect, useImperativeHandle, useRef, useState } from 'react';
import { Mic } from 'lucide-react';
import {createPortal} from 'react-dom';
import {FloatingDictation, type FloatingDictationHandle} from './FloatingDictation';
import {DirectDictation, type DirectDictationHandle} from './DirectDictation';
import type { DocumentEditorHandle } from './DocumentEditor';
import { importMedia, mediaMarkdown } from '../api/pageMedia';
import { SLASH_QUERY_PATTERN } from '../editor/slashQuery';
import { isPublicBeta, floatingDictationEnabled } from '../releaseProfile';
import { VoiceDialog } from './VoiceDialog';
import '../styles/page-media.css';

export interface PageMediaToolsHandle {
  openAttachment: (kind: 'image' | 'audio') => void;
  openDictation: () => void;
  openAudioTools: () => void;
}
interface Props {
  artifactId: string;
  hideButton?: boolean;
  floatingTarget?: Element | null;
  getEditor: () => DocumentEditorHandle | null;
  disabled: boolean;
  onReviewActive: (value: boolean) => void;
  isCurrent: () => boolean;
}

export const PageMediaTools = forwardRef<PageMediaToolsHandle, Props>(function PageMediaTools({ artifactId, getEditor, disabled, onReviewActive, isCurrent, hideButton, floatingTarget }, ref) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [voice, setVoice] = useState(false);
  const [audioVoice, setAudioVoice] = useState(false);
  const floating = floatingDictationEnabled();
  const floatingRef = useRef<FloatingDictationHandle>(null);
  const directRef = useRef<DirectDictationHandle>(null);
  const unavailable = useRef(disabled); unavailable.current = disabled;
  const image = useRef<HTMLInputElement>(null);
  const audio = useRef<HTMLInputElement>(null);
  const alive = useRef(true);
  const current = useRef(isCurrent);
  current.current = isCurrent;
  const insertion = useRef<ReturnType<typeof capture> | null>(null);

  function capture(replaceSlash = false, directSpeech = false) {
    const editor = getEditor()?.getEditor();
    if (!editor || editor.isDestroyed || !editor.isEditable || disabled) throw new Error('Open an editable saved page first.');
    const doc = editor.state.doc;
    const { from, to, $from } = editor.state.selection;
    const match = replaceSlash && from === to ? $from.parent.textBetween(0, $from.parentOffset).match(SLASH_QUERY_PATTERN) : null;
    const start = directSpeech ? to : match ? from - match[1].length - 1 : from;
    const ready = () => {
      if (!alive.current || !current.current() || editor.isDestroyed || editor.state.doc !== doc || !editor.isEditable || unavailable.current) {
        throw new Error('The page changed. Your transcript or imported attachment was kept; choose the insertion point again.');
      }
      return editor.chain().focus().setTextSelection({ from: start, to });
    };
    return {
      markdown: (value: string) => ready().insertContent(value, { contentType: 'markdown' }).command(({ tr }) => {
        const last = tr.doc.lastChild;
        if (last && (last.type.name === 'image' || last.type.name === 'localAudio')) {
          const end = tr.doc.content.size;
          tr.insert(end, tr.doc.type.schema.nodes.paragraph.create());
          tr.setSelection(TextSelection.create(tr.doc, end + 1));
        }
        return true;
      }).run(),
      text: (value: string) => {
        if (!directSpeech) return ready().insertContent({ type: 'text', text: value }).run();
        const left = doc.textBetween(Math.max(0, start - 1), start, '\n', '\ufffc');
        const right = doc.textBetween(to, Math.min(doc.content.size, to + 1), '\n', '\ufffc');
        const before = left && !/\s$/.test(left) && !/^[\s,.!?;:)}\]]/.test(value) ? ' ' : '';
        const after = right && !/^\s/.test(right) && !/\s$/.test(value) && !/^[,.!?;:)}\]]/.test(right) ? ' ' : '';
        const inserted = ready().command(({tr}) => { closeHistory(tr); return true; })
          .insertContent({type:'text', text:before + value + after}).run();
        // Keep speech Undo separate from owner typing on either side.
        if (inserted) editor.view.dispatch(closeHistory(editor.state.tr));
        return inserted;
      },
    };
  }

  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => { onReviewActive(voice || audioVoice || busy); return () => onReviewActive(false); }, [voice, audioVoice, busy, onReviewActive]);

  const begin = (kind: 'image' | 'audio') => {
    if (disabled || busy || voice || audioVoice) return;
    try {
      // Keep the slash token until a validated attachment is ready. Cancelling
      // the picker or failing import must not consume any document text.
      insertion.current = capture(true);
      setError('');
      (kind === 'image' ? image : audio).current?.click();
    } catch (e) { setError(String(e)); }
  };
  const openDictation = () => { if (isPublicBeta() || disabled || busy || voice || audioVoice) return; if (floating) { directRef.current?.start(); return; } try { insertion.current = capture(); setVoice(true); } catch (e) { setError(String(e)); } };
  const openAudioTools = () => { if (isPublicBeta() || disabled || busy || voice || audioVoice) return; if (floating) floatingRef.current?.open(); else openDictation(); };
  useImperativeHandle(ref, () => ({ openAttachment: begin, openDictation, openAudioTools }));

  const add = async (bytes: Uint8Array, name: string, expected: 'image' | 'audio') => {
    if (!insertion.current) throw new Error('Choose an insertion point first.');
    const target = insertion.current;
    const info = await importMedia(artifactId, bytes, expected);
    if (alive.current && !target.markdown(mediaMarkdown(info, name))) {
      throw new Error('The attachment could not be inserted. The original file was kept.');
    }
  };
  const selected = async (file: File | undefined, expected: 'image' | 'audio') => {
    if (!file) return;
    setBusy(true);
    setError('');
    try {
      if (file.size > 20 * 1024 * 1024) throw new Error('Choose a media file up to 20 MiB.');
      await add(new Uint8Array(await file.arrayBuffer()), file.name, expected);
    } catch (e) { if (alive.current) setError(String(e)); }
    finally { if (alive.current) setBusy(false); }
  };

  const insertSpeech = (text: string) => {
    if (!insertion.current) throw new Error('Choose an insertion point first.');
    if (!insertion.current.text(text)) throw new Error('The transcript could not be inserted. Your text is still open.');
  };
  const floatingControl = floating ? <>
    <div className="page-direct-dictation" hidden={audioVoice}><DirectDictation ref={directRef} destinationLabel="this page" disabled={disabled || busy || audioVoice} beforeStart={() => { insertion.current = capture(false, true); setError(''); }} onActive={setVoice} onInsert={insertSpeech}/></div>
    <FloatingDictation ref={floatingRef} returnFocus={() => directRef.current?.focus()} hideLauncher disabled={disabled || busy || voice} beforeStart={() => { insertion.current = capture(); setError(''); }} onActive={setAudioVoice} onInsert={insertSpeech} onRecording={bytes => add(bytes, 'Voice recording.wav', 'audio')} />
  </> : null;
  return <>
    <input ref={image} type="file" accept="image/png,image/jpeg,image/webp,image/gif" aria-label="Choose image attachment" hidden onChange={e => { void selected(e.target.files?.[0], 'image'); e.target.value = ''; }} />
    <input ref={audio} type="file" accept=".wav,.mp3,.ogg,.webm,.m4a,audio/wav,audio/mpeg,audio/ogg,audio/webm,audio/mp4" aria-label="Choose audio attachment" hidden onChange={e => { void selected(e.target.files?.[0], 'audio'); e.target.value = ''; }} />
    {((!isPublicBeta() && !hideButton && !floating) || busy) && <div className="page-media-tools" role="group" aria-label="Page speech input">
      {!isPublicBeta() && !hideButton && !floating && <button type="button" disabled={disabled || busy} onClick={openDictation}><Mic size={16} />Dictate</button>}
      {busy && <span role="status">Adding media…</span>}
    </div>}
    {error && <p role="alert" className="page-media-error">{error}</p>}
    {floatingControl && (floatingTarget ? createPortal(floatingControl, floatingTarget) : floatingControl)}
    {voice && !floating && <VoiceDialog onClose={() => setVoice(false)} onInsert={insertSpeech} onRecording={bytes => add(bytes, 'Voice recording.wav', 'audio')} />}
  </>;
});
