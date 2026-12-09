import React, { createContext, useContext, useEffect, useMemo, useState } from 'react';
import './appearance-preferences.js';

export type Theme = 'light' | 'dark' | 'system';
export type ResolvedTheme = 'light' | 'dark';
export type Palette = 'default' | 'white' | 'sky' | 'meadow' | 'paper' | 'sakura' | 'light-brown';

interface ThemeContextType {
  theme: Theme;
  resolvedTheme: ResolvedTheme;
  palette: Palette;
  setTheme: (theme: Theme) => void;
  setPalette: (palette: Palette) => void;
  toggleTheme: () => void;
}

const ThemeContext = createContext<ThemeContextType | undefined>(undefined);
const defaultPreferences = { theme: 'light' as Theme, palette: 'default' as Palette };

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [preferences, setPreferences] = useState(() =>
    typeof window === 'undefined' ? defaultPreferences : window.SthiraAppearance.read());
  const { theme, palette } = preferences;
  const [systemIsDark, setSystemIsDark] = useState(() =>
    typeof window !== 'undefined' && window.SthiraAppearance.systemIsDark());

  useEffect(() => {
    if (theme !== 'system' || !window.matchMedia) return;
    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    setSystemIsDark(mediaQuery.matches);
    const handleChange = (event: MediaQueryListEvent) => setSystemIsDark(event.matches);
    mediaQuery.addEventListener('change', handleChange);
    return () => mediaQuery.removeEventListener('change', handleChange);
  }, [theme]);

  const resolvedTheme: ResolvedTheme = typeof window === 'undefined' ? 'light' : window.SthiraAppearance.resolve(theme, systemIsDark);

  useEffect(() => {
    window.SthiraAppearance.apply(theme, palette, systemIsDark);
  }, [theme, palette, systemIsDark]);

  const value = useMemo<ThemeContextType>(() => {
    const setTheme = (next: Theme) => {
      if (!window.SthiraAppearance.parseTheme(next)) return;
      if (next === 'system') setSystemIsDark(window.SthiraAppearance.systemIsDark());
      setPreferences(current => ({ ...current, theme: next }));
      try { localStorage.setItem('sthira_theme', next); } catch { /* Memory-only appearance still works. */ }
    };
    const setPalette = (next: Palette) => {
      const validated = window.SthiraAppearance.parsePalette(next);
      if (!validated) return;
      setPreferences(current => ({ ...current, palette: validated }));
      try { localStorage.setItem('sthira_palette', validated); } catch { /* Keep the selected palette in memory. */ }
    };
    return { theme, resolvedTheme, palette, setTheme, setPalette,
      toggleTheme: () => setTheme(resolvedTheme === 'dark' ? 'light' : 'dark') };
  }, [theme, resolvedTheme, palette]);

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
};

const defaultThemeContext: ThemeContextType = {
  ...defaultPreferences,
  resolvedTheme: 'light',
  setTheme: () => {},
  setPalette: () => {},
  toggleTheme: () => {},
};

export const useTheme = (): ThemeContextType => useContext(ThemeContext) ?? defaultThemeContext;
