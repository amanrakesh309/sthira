import React from 'react';
import { Sun, Moon, Monitor } from 'lucide-react';
import { useTheme, type Theme } from '../context/ThemeContext';

interface ThemeToggleProps {
  variant?: 'icon' | 'labeled' | 'selector';
  className?: string;
}

export const ThemeToggle: React.FC<ThemeToggleProps> = ({ variant = 'icon', className = '' }) => {
  const { theme, resolvedTheme, setTheme, toggleTheme } = useTheme();

  if (variant === 'selector') {
    const options: { id: Theme; label: string; icon: React.FC<{ className?: string }> }[] = [
      { id: 'light', label: 'Light', icon: Sun },
      { id: 'dark', label: 'Dark', icon: Moon },
      { id: 'system', label: 'System', icon: Monitor },
    ];

    return (
      <div className={`inline-flex items-center p-1 rounded-xl bg-sthira-surface-muted border border-sthira-border gap-1 ${className}`}>
        {options.map((opt) => {
          const Icon = opt.icon;
          const isActive = theme === opt.id;
          return (
            <button
              key={opt.id}
              type="button"
              data-testid={`theme-option-${opt.id}`}
              aria-pressed={isActive}
              onClick={() => setTheme(opt.id)}
              className={`sthira-segmented-tab flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer ${
                isActive
                  ? 'bg-sthira-canvas text-sthira-text shadow-2xs font-semibold'
                  : 'text-sthira-text-muted hover:text-sthira-text'
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              <span>{opt.label}</span>
            </button>
          );
        })}
      </div>
    );
  }

  if (variant === 'labeled') {
    return (
      <button
        type="button"
        data-testid="theme-toggle-labeled"
        onClick={toggleTheme}
        className={`flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs text-sthira-text hover:bg-sthira-surface-muted transition-colors cursor-pointer ${className}`}
        title={`Current theme: ${theme} (Click to toggle)`}
      >
        {resolvedTheme === 'dark' ? (
          <Sun className="w-3.5 h-3.5 text-amber-500 transition-transform hover:rotate-45" />
        ) : (
          <Moon className="w-3.5 h-3.5 text-sthira-text-muted transition-transform hover:-rotate-12" />
        )}
        <span>{resolvedTheme === 'dark' ? 'Light Mode' : 'Dark Mode'}</span>
      </button>
    );
  }

  // Default 'icon' button
  return (
    <button
      type="button"
      data-testid="theme-toggle-btn"
      onClick={toggleTheme}
      className={`p-1.5 rounded-lg text-sthira-text-muted hover:text-sthira-text hover:bg-sthira-surface-muted transition-colors duration-150 cursor-pointer flex items-center justify-center ${className}`}
      title={resolvedTheme === 'dark' ? 'Switch to Light Mode' : 'Switch to Dark Mode'}
      aria-label="Toggle theme"
    >
      {resolvedTheme === 'dark' ? (
        <Sun className="w-4 h-4 text-amber-400 hover:rotate-45 transition-transform" />
      ) : (
        <Moon className="w-4 h-4 text-sthira-text-muted hover:-rotate-12 transition-transform" />
      )}
    </button>
  );
};
