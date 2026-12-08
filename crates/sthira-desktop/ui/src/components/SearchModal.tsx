import {findSemantic,openSearchSettings,cancelSemanticSearch} from '../api/semanticRetrieval';
import {semanticRetrievalEnabled} from '../releaseProfile';
import { openWorkflowSettings } from '../api/workflowSettings';
import { WorkspaceAnswersPanel } from './WorkspaceAnswersPanel';
import { isPublicBeta } from '../releaseProfile';
import { createPortal } from 'react-dom';
import '../styles/page-dialogs.css';
import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Search, X, Folder, FileText, ArrowRight } from 'lucide-react';
import { searchAll } from '../api/ipc';
import { useDialogFocus } from '../hooks/useDialogFocus';
import { useDelayedPending, useOverlayExitGhost } from '../utils/motion';
import type { SearchResultItem } from '../types/sthira';

interface SearchModalProps {
  isOpen: boolean;
  onClose: () => void;
  onOpenProject: (projectId: string) => void;
  onOpenArtifact: (artifactId: string) => void;
  openerElement?: HTMLElement | null;
  allowWorkspaceAnswers?: boolean;
}

export const SearchModal: React.FC<SearchModalProps> = ({
  isOpen,
  onClose,
  onOpenProject,
  onOpenArtifact,
  openerElement,
  allowWorkspaceAnswers = true,
}) => {
  const [askDraft,setAskDraft]=useState('');
  const resumeAsk=useRef(false);
  useEffect(()=>{const reset=()=>{setAskDraft('');resumeAsk.current=false;setMode('find');setQuery('');setResults([]);};window.addEventListener('sthira:vault-reset',reset);return()=>window.removeEventListener('sthira:vault-reset',reset);},[]);
  const [mode, setMode] = useState<'find' | 'ask'>('find');
  const [meaning,setMeaning]=useState(false),[retrievalNotice,setRetrievalNotice]=useState('');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<SearchResultItem[]>([]);
  const [isSearching, setIsSearching] = useState(false);
  const [searchError, setSearchError] = useState(false);
  const [retry, setRetry] = useState(0);
  const [selectedIndex, setSelectedIndex] = useState<number>(-1);
  const openerRef = useRef<HTMLElement | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const navigatedRef = useRef(false);
  const wasOpenRef = useRef(false);

  if (isOpen && !wasOpenRef.current && typeof document !== 'undefined') {
    navigatedRef.current = false;
    if (openerElement) {
      openerRef.current = openerElement;
    } else {
      const active = document.activeElement as HTMLElement | null;
      if (active && active !== document.body && !active.closest('[role="dialog"]')) {
        openerRef.current = active;
      } else {
        openerRef.current = null;
      }
    }
  }
  wasOpenRef.current = isOpen;

  // Sync explicit opener prop changes and reset search state on open
  useEffect(() => {
    if (isOpen) {
      if (openerElement) openerRef.current = openerElement;
      setMode(resumeAsk.current&&!isPublicBeta()&&allowWorkspaceAnswers?'ask':'find');
      resumeAsk.current=false;
      setQuery('');
      setMeaning(false);setRetrievalNotice('');
      setResults([]);
      setSelectedIndex(-1);
      inputRef.current?.focus();
    }
  }, [isOpen, openerElement]);

  const handleClose = useCallback(() => {
    onClose();
  }, [onClose]);

  useDialogFocus(isOpen, dialogRef, handleClose, {
    initialFocus: inputRef,
    restoreFocusTarget: openerRef,
    shouldRestoreFocus: () => !navigatedRef.current,
  });
  useOverlayExitGhost(isOpen, dialogRef, 'dialog', 'search-modal');
  const showSearchPending = useDelayedPending(isSearching, 140);

  const openSelectedItem = useCallback(
    (item: SearchResultItem) => {
      navigatedRef.current = true;
      if (item.kind === 'project') {
        onOpenProject(item.id);
      } else {
        onOpenArtifact(item.id);
      }
      handleClose();
    },
    [onOpenProject, onOpenArtifact, handleClose]
  );

  useEffect(() => {
    if (!isOpen || mode !== 'find') return;

    let cancelled = false;
    const semanticRequest=`retrieval:query:${crypto.randomUUID()}`;
    setResults([]); setSelectedIndex(-1); setSearchError(false);setRetrievalNotice('');
    setIsSearching(!!query.trim());
    const timer = setTimeout(async () => {
      if (query.trim()) {
        setIsSearching(true);
        try {
          const semantic=meaning&&semanticRetrievalEnabled()&&allowWorkspaceAnswers;
          const matches=semantic?await findSemantic(query,semanticRequest):null;
          const res=matches?matches.hits.map(p=>({id:p.artifact_id,title:p.title,kind:'document',excerpt:p.preview??p.excerpt,project_id:null})):await searchAll(query);
          if(cancelled)return;
          setRetrievalNotice(matches?.notice||'');
          setResults(res);
          setSelectedIndex(res.length > 0 ? 0 : -1);
        } catch (err) {
          if(cancelled)return;
          setSearchError(true);
          setResults([]);
          setSelectedIndex(-1);
        } finally {
          if(!cancelled)setIsSearching(false);
        }
      } else {
        setResults([]);
        setSelectedIndex(-1);
      }
    }, meaning?500:150);

    return () => { cancelled=true; clearTimeout(timer); if(meaning)void cancelSemanticSearch(semanticRequest).catch(()=>{}); };
  }, [query, isOpen, retry, mode,meaning,allowWorkspaceAnswers]);

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.nativeEvent.isComposing) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        handleClose();
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        setSelectedIndex((prev) => (results.length > 0 ? (prev + 1) % results.length : -1));
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        setSelectedIndex((prev) =>
          results.length > 0 ? (prev - 1 + results.length) % results.length : -1
        );
      } else if (e.key === 'Enter') {
        if (selectedIndex >= 0 && selectedIndex < results.length) {
          e.preventDefault();
          openSelectedItem(results[selectedIndex]);
        }
      }
    },
    [handleClose, results, selectedIndex, openSelectedItem]
  );

  useEffect(() => {
    if (isOpen && selectedIndex >= 0 && results[selectedIndex]) {
      document.getElementById(`search-item-${results[selectedIndex].id}`)?.scrollIntoView?.({block: 'nearest'});
    }
  }, [selectedIndex, results, isOpen]);

  if (!isOpen) return null;

  return createPortal(
    <div
      className="workspace-search-layer sthira-motion-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) handleClose();
      }}
      role="presentation"
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label="Search workspace"
        data-testid="search-workspace-dialog"
        className="workspace-search-dialog sthira-motion-dialog"
      >
        {!isPublicBeta() && allowWorkspaceAnswers && <div className="workspace-search-modes" role="group" aria-label="Search intention"><button type="button" aria-pressed={mode === 'find'} onClick={() => setMode('find')}>Find pages & projects</button><button type="button" aria-pressed={mode === 'ask'} onClick={() => setMode('ask')}>Ask your workspace</button></div>}
        {mode === 'ask' && !isPublicBeta() && allowWorkspaceAnswers ? <><div className="workspace-answer-header"><h2>Saved-page answers</h2><button type="button" className="workspace-search-close" aria-label="Close search" onClick={handleClose}><X size={18} aria-hidden="true" /></button></div><WorkspaceAnswersPanel initialQuestion={askDraft} onQuestionChange={setAskDraft} onOpenSettings={()=>{resumeAsk.current=true;handleClose();openWorkflowSettings();}} onOpenArtifact={id => { navigatedRef.current = true; onOpenArtifact(id); handleClose(); }} /></> : <>
        {/* Search Input Row */}
        <div className="workspace-search-input-row">
          <div className="workspace-search-field">
          <Search className="w-4 h-4 text-[var(--sthira-text-muted)] mr-3 shrink-0" />
          <input
            ref={inputRef}
            type="text"
            aria-label="Search workspace entities"
            aria-activedescendant={
              selectedIndex >= 0 && results[selectedIndex]
                ? `search-item-${results[selectedIndex].id}`
                : undefined
            }
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="Search names and page content…"
            className="workspace-search-input"
          />
          {query && (
            <button
              type="button"
              aria-label="Clear search input"
              onClick={() => {
                setQuery('');
                inputRef.current?.focus();
              }}
              className="workspace-search-clear"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
          </div>
          <button
            type="button"
            aria-label="Close search"
            onClick={handleClose}
            className="workspace-search-close"
          >
            <kbd>Esc</kbd>
          </button>
        </div>

        {semanticRetrievalEnabled()&&allowWorkspaceAnswers&&<div className="workspace-search-modes workspace-search-meaning"><label><input type="checkbox" checked={meaning} onChange={e=>setMeaning(e.target.checked)}/> Include meaning in page content <span className="workspace-search-ai-label">AI</span></label><button type="button" onClick={()=>{handleClose();openSearchSettings();}}>Search status</button></div>}
        {retrievalNotice&&<p role="status" className="workspace-answer-attribution workspace-search-retrieval-notice">{retrievalNotice}</p>}

        {/* Results List */}
        <div
          role="listbox"
          aria-label="Search results"
          className="workspace-search-results"
        >
          {showSearchPending && (
            <div className="sthira-pending-bar mb-2" aria-hidden="true" />
          )}
          {isSearching && (
            <div className="workspace-search-empty" role="status">
              Searching your workspace…
            </div>
          )}

          {searchError && <div className="workspace-search-empty" role="alert">
            <p>Couldn’t search your workspace.</p>
            <button type="button" className="sthira-button-secondary" onClick={() => { setRetry(value => value + 1); inputRef.current?.focus(); }}>Retry search</button>
          </div>}
          {!isSearching && !searchError && query.trim() && results.length === 0 && (
            <div className="workspace-search-empty">
              No matching projects or pages found for &ldquo;{query}&rdquo;.
            </div>
          )}

          {!isSearching && !query.trim() && (
            <div className="workspace-search-empty">
              Search saved page names, their contents and projects. Imported files are included once saved as pages. No AI or web search is used.
            </div>
          )}

          {results.map((item, index) => {
            const isSelected = index === selectedIndex;
            return (
              <div
                key={item.id}
                id={`search-item-${item.id}`}
                role="option"
                aria-selected={isSelected}
                tabIndex={0}
                aria-label={`Open ${item.title}`}
                onMouseEnter={() => setSelectedIndex(index)}
                onFocus={() => setSelectedIndex(index)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    e.stopPropagation();
                    openSelectedItem(item);
                  } else if (e.key === 'ArrowDown' && results.length > 0) {
                    e.preventDefault();
                    const next = (index + 1) % results.length;
                    setSelectedIndex(next);
                    document.getElementById(`search-item-${results[next].id}`)?.focus();
                  } else if (e.key === 'ArrowUp' && results.length > 0) {
                    e.preventDefault();
                    const prev = (index - 1 + results.length) % results.length;
                    setSelectedIndex(prev);
                    document.getElementById(`search-item-${results[prev].id}`)?.focus();
                  }
                }}
                onClick={() => openSelectedItem(item)}
                className={`workspace-search-result p-3 rounded-xl border transition-[background-color,border-color] duration-75 cursor-pointer flex items-center justify-between group ${
                  isSelected
                    ? 'bg-[var(--sthira-surface-muted)] border-[var(--sthira-primary)] shadow-2xs'
                    : 'border-transparent hover:bg-[var(--sthira-canvas)] hover:border-[var(--sthira-border)]'
                }`}
              >
                <div className="workspace-search-result-main">
                  <div
                    className={`w-7 h-7 rounded-lg flex items-center justify-center shrink-0 mt-0.5 ${
                      isSelected
                        ? 'bg-[var(--sthira-primary)] text-[var(--sthira-on-primary)]'
                        : 'bg-[var(--sthira-surface-muted)] text-[var(--sthira-text)]'
                    }`}
                  >
                    {item.kind === 'project' ? (
                      <Folder className="w-3.5 h-3.5" />
                    ) : (
                      <FileText className="w-3.5 h-3.5" />
                    )}
                  </div>
                  <div>
                    <h4 className="workspace-search-result-title">
                      {item.title}
                    </h4>
                    {item.excerpt && (
                      <p className="text-xs text-[var(--sthira-text-muted)] mt-0.5 line-clamp-1">
                        {item.excerpt}
                      </p>
                    )}
                  </div>
                </div>
                <ArrowRight
                  className={`w-3.5 h-3.5 transition-[color,transform] duration-100 shrink-0 ml-3 ${
                    isSelected
                      ? 'text-[var(--sthira-primary)] translate-x-0.5'
                      : 'text-[var(--sthira-text-muted)] group-hover:text-[var(--sthira-text)] group-hover:translate-x-0.5'
                  }`}
                />
              </div>
            );
          })}
        </div>
        <footer className="workspace-search-footer"><span><kbd>↑</kbd><kbd>↓</kbd> Move through results</span><span><kbd>Enter</kbd> Open</span></footer>
        </>}
      </div>
    </div>, document.body,
  );
};
