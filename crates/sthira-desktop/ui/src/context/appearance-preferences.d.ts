import type { Palette, ResolvedTheme, Theme } from './ThemeContext';

declare global {
  interface Window {
    SthiraAppearance: {
      parseTheme: (value: unknown) => Theme | null;
      parsePalette: (value: unknown) => Palette | null;
      read: () => { theme: Theme; palette: Palette };
      resolve: (theme: Theme, systemIsDark: boolean) => ResolvedTheme;
      apply: (theme: Theme, palette: Palette, systemIsDark: boolean) => void;
      systemIsDark: () => boolean;
    };
  }
}
export {};
