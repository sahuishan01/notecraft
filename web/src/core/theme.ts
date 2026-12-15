import { useCallback, useEffect, useState } from 'react';

export type ThemeMode = 'light' | 'dark';
export type FontScale = 'compact' | 'standard' | 'comfortable';
export type LineWidth = 'narrow' | 'balanced' | 'wide';
export type EditorFont = 'sans' | 'serif' | 'mono';

export interface WorkspacePreferences {
  fontScale: FontScale;
  lineWidth: LineWidth;
  editorFont: EditorFont;
}

const PREFS_KEY = 'notecraft-prefs-v1';

const DEFAULT_PREFS: WorkspacePreferences = {
  fontScale: 'standard',
  lineWidth: 'balanced',
  editorFont: 'sans',
};

const FONT_SCALE_CSS: Record<FontScale, string> = {
  compact: '14px',
  standard: '15.5px',
  comfortable: '17.5px',
};

const LINE_WIDTH_CSS: Record<LineWidth, string> = {
  narrow: '60ch',
  balanced: '72ch',
  wide: '92ch',
};

const EDITOR_FONT_CSS: Record<EditorFont, string> = {
  sans: 'var(--nc-font-sans)',
  serif: 'var(--nc-font-serif)',
  mono: 'var(--nc-font-mono)',
};

export function loadWorkspacePreferences(): WorkspacePreferences {
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    if (!raw) return DEFAULT_PREFS;
    const parsed = JSON.parse(raw) as Partial<WorkspacePreferences>;
    return {
      fontScale:
        parsed.fontScale && parsed.fontScale in FONT_SCALE_CSS ? parsed.fontScale : 'standard',
      lineWidth:
        parsed.lineWidth && parsed.lineWidth in LINE_WIDTH_CSS ? parsed.lineWidth : 'balanced',
      editorFont:
        parsed.editorFont && parsed.editorFont in EDITOR_FONT_CSS ? parsed.editorFont : 'sans',
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

export function applyWorkspacePreferences(prefs: WorkspacePreferences): void {
  const root = document.documentElement;
  root.style.setProperty('--nc-editor-font-size', FONT_SCALE_CSS[prefs.fontScale]);
  root.style.setProperty('--nc-note-max-w', LINE_WIDTH_CSS[prefs.lineWidth]);
  root.style.setProperty('--nc-editor-font-family', EDITOR_FONT_CSS[prefs.editorFont]);
}

export function useWorkspacePreferences() {
  const [prefs, setPrefs] = useState<WorkspacePreferences>(loadWorkspacePreferences);

  useEffect(() => {
    applyWorkspacePreferences(prefs);
    try {
      localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {
      // ignore storage errors
    }
  }, [prefs]);

  const updatePrefs = useCallback((patch: Partial<WorkspacePreferences>) => {
    setPrefs((prev) => ({ ...prev, ...patch }));
  }, []);

  return { prefs, updatePrefs };
}

export function getInitialTheme(): ThemeMode {
  const attr = document.documentElement.getAttribute('data-theme');
  if (attr === 'light' || attr === 'dark') return attr;
  try {
    const saved = localStorage.getItem('notecraft-theme');
    if (saved === 'light' || saved === 'dark') return saved;
  } catch {
    // ignore storage errors
  }
  if (typeof window !== 'undefined' && window.matchMedia) {
    return window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
  }
  return 'dark';
}

export function useTheme() {
  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    try {
      localStorage.setItem('notecraft-theme', theme);
    } catch {
      // ignore storage errors
    }
    window.dispatchEvent(new CustomEvent('notecraft:theme-changed', { detail: theme }));
  }, [theme]);

  const toggleTheme = useCallback(() => {
    setTheme((t) => (t === 'dark' ? 'light' : 'dark'));
  }, []);

  return { theme, toggleTheme };
}
