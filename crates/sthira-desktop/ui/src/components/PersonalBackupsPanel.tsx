import { useEffect, useRef, useState } from 'react';
import { Archive, FolderOpen } from 'lucide-react';
import { isTauri } from '../api/ipc';
import {
  personalBackupInfo, createPersonalBackup, previewPersonalRestore, restorePersonalBackup,
  cancelPersonalRecovery, discardPersonalRestore, openRestoredVault,
  type PersonalBackupInfo, type PersonalRestorePreview, type RecoveryReceipt,
} from '../api/personalBackups';
import '../styles/personal-backups.css';

export function PersonalBackupsPanel({ beforeBackup }: { beforeBackup?: () => Promise<boolean> }) {
  const [info, setInfo] = useState<PersonalBackupInfo | null>(null);
  const [preview, setPreview] = useState<PersonalRestorePreview | null>(null);
  const [receipt, setReceipt] = useState<RecoveryReceipt | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState('');
  const [backgroundBusy, setBackgroundBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const alive = useRef(true);
  const sequence = useRef(0);
  useEffect(() => {
    alive.current = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const load = async () => {
      try {
        const value = await personalBackupInfo();
        if (!alive.current) return;
        setInfo(value); setBackgroundBusy(!!value?.running);
        if (value?.running) { timer = setTimeout(() => void load(), 1000); return; }
        if (value?.outcome?.error) setError(value.outcome.error);
        else if (value?.outcome?.path) {
          if (value.outcome.kind === 'restore') setReceipt({ path: value.outcome.path, warning: value.outcome.warning });
          setNotice(`${value.outcome.kind === 'restore' ? 'Restored vault' : 'Backup saved'}: ${value.outcome.path}`);
        }
      } catch (e) { if (alive.current) setError(String(e)); }
    };
    if (isTauri) void load();
    return () => { alive.current = false; sequence.current++; if (timer) clearTimeout(timer); };
  }, []);
  const working = !!busy || backgroundBusy;
  const run = async (label: string, action: () => Promise<void>) => {
    const current = ++sequence.current;
    setBusy(label); setError(''); setNotice('');
    try { await action(); }
    catch (e) { if (alive.current && sequence.current === current) setError(String(e)); }
    finally { if (alive.current && sequence.current === current) setBusy(''); }
  };
  const create = () => run('Creating personal backup…', async () => {
    if (beforeBackup && !(await beforeBackup())) throw new Error('Save the current document before creating a backup. Its unsaved text is still in the editor.');
    const result = await createPersonalBackup();
    if (alive.current) setNotice(result ? `Backup saved to ${result.path}.${result.warning ? ` ${result.warning}` : ''}` : 'Backup cancelled. No file was created.');
  });
  const choose = () => run('Preparing restore preview…', async () => {
    setPreview(null); setConfirmed(false); setReceipt(null);
    const value = await previewPersonalRestore();
    if (alive.current) { setPreview(value); if (!value) setNotice('Restore selection cancelled. The current vault is unchanged.'); }
  });
  const restore = () => {
    if (!preview || !confirmed) return;
    const ticketId = preview.ticketId;
    return run('Restoring to a new vault…', async () => {
      const result = await restorePersonalBackup(ticketId);
      if (alive.current) { setReceipt(result); setPreview(null); setConfirmed(false); setNotice('The restored vault is ready. Your current vault remains open.'); }
    });
  };
  const discard = () => run('Closing restore preview…', async () => {
    await discardPersonalRestore(); if (alive.current) { setPreview(null); setConfirmed(false); setNotice('Restore preview closed. Nothing was restored.'); }
  });
  const supported = isTauri && info?.supported;
  return <section className="personal-backups" aria-labelledby="personal-backups-title">
    <header><h3 id="personal-backups-title"><Archive size={18} aria-hidden="true" />Personal backup &amp; restore</h3>
      <p>Keep a portable copy of saved documents, relationships, history, templates, Markdown files and supported image/audio attachments.</p></header>
    {info?.vaultPath && <p className="personal-backups-path"><span>Current vault</span><code>{info.vaultPath}</code></p>}
    <p>Provider keys, account sessions and active agent credentials are excluded. Backups contain private content and are unencrypted. Keep them somewhere you trust.</p>
    <div className="personal-backups-actions">
      <button type="button" className="settings-btn-primary" disabled={!supported || working} onClick={() => void create()}>Create personal backup</button>
      <button type="button" className="settings-btn-secondary" disabled={!supported || working} onClick={() => void choose()}>Choose backup to restore</button>
    </div>
    {!isTauri && <p>This recovery flow is available in the desktop app.</p>}
    {isTauri && info && !info.supported && <p>Native personal backup and restore is currently available on Linux and macOS.</p>}
    <details><summary>What is included?</summary><p>Saved personal content and its database history, including archived documents, project links, objects, canvases, conversations and memories. UTF-8 Markdown files outside private metadata folders and imported page media are included. Saved personal Home layouts, including row arrangements and source destinations, are included too.</p>
      <p>Unsaved editor text, team workspace data, unsupported external attachments, downloaded models and browser preferences are excluded. The active editor is saved before backup. Initial limits: 128 MiB, 250,000 records, 10,000 Markdown files, 16 MiB per Markdown file, plus up to 64 MiB of imported media. Restore requires a compatible Sthira database version.</p></details>
    {working && <div className="personal-backups-actions"><p role="status">{busy || 'Personal recovery is running…'}</p><button type="button" className="settings-btn-secondary" onClick={() => {
      void cancelPersonalRecovery().then(cancelled => {
        if (alive.current) setNotice(cancelled ? 'Cancellation requested. Waiting for recovery to stop safely.' : 'Publication may already be finishing. Check the final result.');
      }).catch(e => { if (alive.current) setError(String(e)); });
    }}>Cancel recovery</button></div>}
    {error && <p role="alert" className="personal-backups-error">{error}</p>}
    {notice && <p role="status" className="personal-backups-notice">{notice}</p>}
    {preview && <article className="personal-restore-preview" aria-label="Personal restore preview">
      <h4>Review personal restore</h4>
      <dl><div><dt>Captured</dt><dd>{new Date(preview.summary.capturedAtMs).toLocaleString()}</dd></div>
        <div><dt>Saved documents</dt><dd>{preview.summary.counts.artifacts ?? 0}</dd></div>
        <div><dt>Projects</dt><dd>{preview.summary.counts.projects ?? 0}</dd></div>
        <div><dt>Document revisions</dt><dd>{preview.summary.counts.artifact_revisions ?? 0}</dd></div>
        <div><dt>Markdown files</dt><dd>{preview.summary.markdownFiles}</dd></div><div><dt>Media files</dt><dd>{preview.summary.mediaFiles ?? 0}</dd></div></dl>
      <p className="personal-backups-path"><span>New vault folder</span><code>{preview.destination}</code></p>
      <details><summary>Checksum and record counts</summary><code className="personal-backups-checksum">{preview.summary.checksumSha256}</code><p>A checksum detects corruption; it does not verify who made the backup.</p><dl>{Object.entries(preview.summary.counts).filter(([, count]) => count > 0).map(([table, count]) => <div key={table}><dt>{table.replace(/_/g, ' ')}</dt><dd>{count}</dd></div>)}</dl></details>
      <p>The current vault stays unchanged. Scheduled topics will be paused and unfinished work interrupted. Re-enter provider keys and reconnect agents after restore.</p>
      <label className="personal-restore-confirm"><input type="checkbox" checked={confirmed} disabled={working} onChange={e => setConfirmed(e.target.checked)} /><span>I trust this backup and want to restore it into the new folder shown above.</span></label>
      <div className="personal-backups-actions"><button type="button" className="settings-btn-primary" disabled={working || !confirmed} onClick={() => void restore()}>Restore to new vault</button><button type="button" className="settings-btn-secondary" disabled={working} onClick={() => void discard()}>Close preview</button></div>
    </article>}
    {receipt && <article className="personal-restore-preview" aria-label="Restored personal vault"><h4>Restored vault</h4><code className="personal-backups-checksum">{receipt.path}</code>{receipt.warning && <p role="alert">{receipt.warning}</p>}<button type="button" className="settings-btn-secondary" disabled={working} onClick={() => void run('Opening restored vault…', async () => { await openRestoredVault(); if (alive.current) setNotice('The restored vault was opened in another Sthira window.'); })}><FolderOpen size={16} aria-hidden="true" />Open restored vault</button></article>}
  </section>;
}
