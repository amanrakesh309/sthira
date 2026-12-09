import { useState } from 'react';
import { addSearchProviderPreset, type SearchProviderPresetId } from '../api/ipc';
import type { SearchProviderEntry } from '../types/sthira';

export function SearchProviderPresetPicker({ onAdded }: { onAdded: (provider: SearchProviderEntry) => void }) {
  const [preset, setPreset] = useState<SearchProviderPresetId>('keenable');
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const add = async () => {
    setAdding(true); setError(null);
    try { onAdded(await addSearchProviderPreset(preset)); }
    catch (err) { setError(typeof err === 'string' ? err : err instanceof Error ? err.message : 'Could not add this search provider.'); }
    finally { setAdding(false); }
  };
  return <section className="rounded-2xl border border-sthira-border bg-sthira-surface p-5 space-y-3" aria-label="Add search provider preset">
    <label htmlFor="search-provider-preset" className="block text-sm font-semibold text-sthira-text">Provider preset</label>
    <div className="flex flex-wrap gap-3">
      <select id="search-provider-preset" value={preset} disabled={adding} onChange={event => { setPreset(event.target.value as SearchProviderPresetId); setError(null); }}
        className="min-w-0 flex-1 rounded-xl border border-sthira-border bg-sthira-surface-muted px-3 py-2 text-sm text-sthira-text">
        <option value="keenable">Keenable · no key required</option><option value="ollama-search">Ollama Search · account key required</option>
      </select>
      <button type="button" className="settings-btn-secondary" disabled={adding} onClick={() => { void add(); }}>{adding ? 'Adding…' : 'Add provider'}</button>
    </div>
    <p className="text-xs leading-relaxed text-sthira-text-muted">
      {preset === 'keenable' ? 'Search queries go to Keenable over the internet. No key required; shared limits apply. Keenable logs queries, results and connection metadata under its data policy.'
        : "Search queries go to Ollama’s hosted service, including when your selected model runs locally. Requires an Ollama account API key. Provider limits apply."}
      {' '}<a href={preset === 'keenable' ? 'https://docs.keenable.ai/data-privacy' : 'https://docs.ollama.com/capabilities/web-search'} target="_blank" rel="noreferrer" className="underline underline-offset-2">{preset === 'keenable' ? 'Provider privacy details' : 'Ollama Search details'}</a>
    </p>
    <p className="text-xs text-sthira-text-muted">Added disabled and not primary. Save configuration, enable, then test. Existing choices stay as configured.</p>
    {error && <p role="alert" className="text-sm text-sthira-danger">{error}</p>}
  </section>;
}
