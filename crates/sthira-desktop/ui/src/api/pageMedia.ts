import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './ipc';
export interface MediaInfo { id: string; mime: string; kind: 'image' | 'audio'; bytes: number }
export const mediaId = (src: string): string | null => /^sthira-media:([a-f0-9]{64}\.(?:png|jpg|webp|gif|wav|mp3|ogg|webm|m4a))$/.exec(src)?.[1] ?? null;
export function encodeBytes(bytes: Uint8Array): string { let binary = ''; for (let i=0;i<bytes.length;i+=8192) binary += String.fromCharCode(...bytes.subarray(i,i+8192)); return btoa(binary); }
export async function importMedia(artifactId: string, bytes: Uint8Array, expectedKind: 'image'|'audio'): Promise<MediaInfo> {
  if (!isTauri) throw new Error('Add media in the Sthira desktop app. Browser previews do not save attachments.');
  if (!bytes.length || bytes.length > 20*1024*1024) throw new Error('Choose a media file up to 20 MiB.');
  return invoke('cmd_import_page_media', { artifactId, expectedKind, dataBase64: encodeBytes(bytes) });
}
export async function readMedia(id: string): Promise<{ info: MediaInfo; bytes: Uint8Array }> {
  if (!mediaId(`sthira-media:${id}`)) throw new Error('Invalid media reference.');
  const result = await invoke<{info: MediaInfo; dataBase64: string}>('cmd_read_page_media', { id });
  return { info: result.info, bytes: Uint8Array.from(atob(result.dataBase64), c => c.charCodeAt(0)) };
}
export function mediaMarkdown(info: MediaInfo, name: string): string {
  const label = name.replace(/[\\[\]\r\n]/g,' ').trim().slice(0,200) || (info.kind === 'image' ? 'Image' : 'Audio');
  return info.kind === 'image' ? `\n\n![${label}](sthira-media:${info.id})\n\n` : `\n\n\`\`\`sthira-audio\n${JSON.stringify({ id: info.id, label })}\n\`\`\`\n\n`;
}
export function parseAudioBlock(raw: string): {id: string; label: string} | null {
  try { const value: unknown = JSON.parse(raw); if (!value || typeof value !== 'object') return null; const item=value as Record<string,unknown>;
    if (typeof item.id !== 'string' || !mediaId(`sthira-media:${item.id}`) || !/\.(wav|mp3|ogg|webm|m4a)$/.test(item.id)) return null;
    return {id:item.id,label:typeof item.label === 'string' ? item.label.slice(0,200) : 'Audio'};
  } catch { return null; }
}
