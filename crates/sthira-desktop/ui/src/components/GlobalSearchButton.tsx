import { Search } from 'lucide-react';
import '../styles/global-search.css';

export function GlobalSearchButton({ onOpen }: { onOpen: () => void }) {
  const shortcut = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘K' : 'Ctrl K';
  return <button type="button" className="global-search-trigger" data-guide-target="search"
    onClick={event => { event.currentTarget.focus(); onOpen(); }} aria-label="Search your knowledge" title={`Search your knowledge (${shortcut})`}>
    <Search size={16} aria-hidden="true" />
    <span>Search your knowledge…</span>
    <kbd aria-hidden="true">{shortcut}</kbd>
  </button>;
}
