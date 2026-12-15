import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { ThemeProvider, useTheme } from '../context/ThemeContext';
import { ThemeToggle } from '../components/ThemeToggle';

function DraftWithAppearance() {
  const appearance = useTheme() as ReturnType<typeof useTheme> & {
    palette?: string;
    setPalette?: (value: string) => void;
  };
  const [draft, setDraft] = useState('A thought worth keeping');
  return <>
    <textarea aria-label="Draft" value={draft} onChange={event => setDraft(event.target.value)} />
    <button onClick={() => appearance.setPalette?.('sky')}>Choose Sky</button>
    <span data-testid="selected-palette">{appearance.palette}</span>
    <ThemeToggle variant="selector" />
  </>;
}

function installSystemPreference(dark: boolean) {
  const listeners = new Set<(event: MediaQueryListEvent) => void>();
  const media = {
    matches: dark,
    media: '(prefers-color-scheme: dark)',
    addEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: (event: MediaQueryListEvent) => void) => listeners.delete(listener),
  };
  vi.stubGlobal('matchMedia', () => media);
  return (matches: boolean) => {
    media.matches = matches;
    act(() => listeners.forEach(listener => listener({ matches } as MediaQueryListEvent)));
  };
}

describe('Independent appearance palettes', () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.removeAttribute('data-palette');
    document.documentElement.removeAttribute('data-theme');
    history.replaceState({}, '', '/');
    installSystemPreference(false);
  });
  afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); localStorage.clear(); });

  it('loads the saved palette and existing dark preference without rewriting storage', () => {
    localStorage.setItem('sthira_theme', 'dark');
    localStorage.setItem('sthira_palette', 'meadow');
    const write = vi.spyOn(Storage.prototype, 'setItem');
    render(<ThemeProvider><DraftWithAppearance /></ThemeProvider>);
    expect(document.documentElement.dataset.palette).toBe('meadow');
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(screen.getByTestId('selected-palette')).toHaveTextContent('meadow');
    expect(write).not.toHaveBeenCalled();
  });

  it('changes the palette without remounting or losing draft and selection, or changing brightness', () => {
    localStorage.setItem('sthira_theme', 'dark');
    render(<ThemeProvider><DraftWithAppearance /></ThemeProvider>);
    const draft = screen.getByRole('textbox', { name: 'Draft' }) as HTMLTextAreaElement;
    fireEvent.change(draft, { target: { value: 'A newer thought to preserve' } });
    draft.setSelectionRange(2, 7);
    fireEvent.click(screen.getByRole('button', { name: 'Choose Sky' }));
    expect(document.documentElement.dataset.palette).toBe('sky');
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(screen.getByRole('textbox', { name: 'Draft' })).toBe(draft);
    expect(draft.value).toBe('A newer thought to preserve');
    expect([draft.selectionStart, draft.selectionEnd]).toEqual([2, 7]);
    expect(localStorage.getItem('sthira_palette')).toBe('sky');
    expect(localStorage.getItem('sthira_theme')).toBe('dark');
  });

  it('falls back from an unknown palette without replacing the saved owner value', () => {
    localStorage.setItem('sthira_palette', 'future-owner-palette');
    render(<ThemeProvider><DraftWithAppearance /></ThemeProvider>);
    expect(document.documentElement.dataset.palette).toBe('default');
    expect(localStorage.getItem('sthira_palette')).toBe('future-owner-palette');
  });

  it('resolves System and follows OS changes while retaining the selected palette', () => {
    const changeSystem = installSystemPreference(true);
    localStorage.setItem('sthira_theme', 'system');
    localStorage.setItem('sthira_palette', 'paper');
    render(<ThemeProvider><DraftWithAppearance /></ThemeProvider>);
    expect(document.documentElement.dataset.theme).toBe('dark');
    changeSystem(false);
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(document.documentElement.dataset.palette).toBe('paper');
    expect(localStorage.getItem('sthira_theme')).toBe('system');
  });

  it('keeps appearance usable in memory when browser storage is unavailable', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('storage unavailable'); });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('storage unavailable'); });
    render(<ThemeProvider><DraftWithAppearance /></ThemeProvider>);
    fireEvent.click(screen.getByRole('button', { name: 'Choose Sky' }));
    fireEvent.click(screen.getByRole('button', { name: 'Dark' }));
    expect(document.documentElement.dataset.palette).toBe('sky');
    expect(document.documentElement.dataset.theme).toBe('dark');
  });
});
