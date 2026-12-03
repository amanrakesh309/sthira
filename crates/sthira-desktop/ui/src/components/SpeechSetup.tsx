import { isTauri } from '../api/ipc';
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
interface Pack { installed: boolean; downloading: boolean; downloadedBytes: number; totalBytes: number; modelName: string }
export function SpeechSetup({ disabled = false, onChanged }: { disabled?: boolean; onChanged?: () => void }) {
  const [pack, setPack] = useState<Pack | null>(null), [busy, setBusy] = useState(false), [error, setError] = useState('');
  const alive = useRef(true), changed = useRef(onChanged); changed.current = onChanged;
  const refresh = useCallback(async () => { const value = await invoke<Pack>('cmd_speech_pack_status'); if (alive.current) setPack(value); }, []);
  useEffect(() => {
    alive.current = true;
    if (!isTauri) return () => { alive.current=false; };
    void refresh().catch(reason => { if (alive.current) setError(String(reason)); });
    const timer = setInterval(() => { void refresh().catch(() => {}); }, 1000);
    return () => { alive.current = false; clearInterval(timer); };
  }, [refresh]);
  const run = async (command: string) => {
    setBusy(true); setError('');
    try { await invoke(command); await refresh(); if (alive.current) changed.current?.(); }
    catch (reason) { if (alive.current) setError(String(reason)); }
    finally { if (alive.current) setBusy(false); }
  };
  const downloading = pack?.downloading || busy;
  if (!isTauri) return <section aria-label="English speech pack"><p>Speech setup is available in the desktop app. Browser previews do not install models or record audio.</p></section>;
  return <section className="speech-pack-setup" aria-label="English speech pack">
    <p>English dictation runs on this device with Sthira’s built-in Whisper runtime. Download the base.en pack once (142 MiB); audio stays local. You can also choose a compatible model already on your device.</p>
    {!pack && !error && <p role="status">Checking speech setup…</p>}
    {pack && <>
      <p role="status">{pack.downloading ? `Downloading English pack: ${Math.min(100, Math.round(pack.downloadedBytes / pack.totalBytes * 100))}%` : pack.installed ? 'English speech pack installed. An explicitly chosen local model takes precedence.' : 'English speech pack not installed.'}</p>
      {pack.downloading && <progress aria-label="English pack download" value={pack.downloadedBytes} max={pack.totalBytes} />}
      <div className="voice-actions"><button type="button" className="sthira-button-primary" disabled={disabled || downloading} onClick={() => void run('cmd_install_speech_pack')}>{pack.installed ? 'Reinstall English pack' : 'Download English pack'}</button>
        {downloading && <button type="button" className="sthira-button-secondary" onClick={() => { void invoke('cmd_cancel_speech', { requestId:'english-pack-download' }).catch(reason => setError(String(reason))); }}>Cancel download</button>}
        {pack.installed && <button type="button" className="sthira-button-secondary" disabled={disabled || downloading} onClick={() => { if (window.confirm('Remove the managed English speech pack? Your documents, recordings and other local models stay on this device.')) void run('cmd_remove_speech_pack'); }}>Remove English pack</button>}
        <button type="button" className="sthira-button-secondary" disabled={disabled || downloading} onClick={() => void run('cmd_choose_speech_model')}>Choose local model</button>
      </div>
    </>}
    {error && <p role="alert" className="page-media-error">{error}</p>}
    {!pack && error && <button type="button" className="sthira-button-secondary" onClick={() => { setError(''); void refresh().catch(reason => setError(String(reason))); }}>Retry speech setup</button>}
  </section>;
}
