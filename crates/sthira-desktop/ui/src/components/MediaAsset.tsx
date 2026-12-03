import { useEffect, useState } from 'react';
import { readMedia } from '../api/pageMedia';
import { EditorImage } from './EditorImage';
import '../styles/page-media.css';

export function MediaAsset({ id, label, kind, inline = false, editorImage = false }: {
  id: string;
  label: string;
  kind: 'image' | 'audio';
  inline?: boolean;
  editorImage?: boolean;
}) {
  const [source, setSource] = useState('');
  const [error, setError] = useState('');

  useEffect(() => {
    let alive = true;
    let url = '';
    setSource('');
    setError('');
    void readMedia(id).then(result => {
      if (!alive) return;
      if (result.info.kind !== kind) throw new Error('Attachment type changed.');
      const bytes = new Uint8Array(result.bytes.length);
      bytes.set(result.bytes);
      url = URL.createObjectURL(new Blob([bytes.buffer], { type: result.info.mime }));
      setSource(url);
    }).catch(() => {
      if (alive) setError('This attachment is unavailable. Its saved reference was kept.');
    });
    return () => {
      alive = false;
      if (url) URL.revokeObjectURL(url);
    };
  }, [id, kind]);

  const Frame = inline ? 'span' : 'figure';
  return <Frame className={`page-media page-media-${kind}`} contentEditable={false}>
    {error ? <span role="status">{error}</span> : source ? kind === 'image' ? (
      editorImage ? <EditorImage src={source} alt={label} onError={() => setError('This image could not be displayed. Its saved reference was kept.')} /> : <img src={source} alt={label} onError={() => setError('This image could not be displayed. Its saved reference was kept.')} />
    ) : (
      <audio controls preload="metadata" src={source} aria-label={label} onError={() => setError('This audio format cannot be played on this device. Its saved reference was kept.')} />
    ) : <span role="status">Loading attachment…</span>}
    {label && <span className="page-media-caption">{label}</span>}
  </Frame>;
}
