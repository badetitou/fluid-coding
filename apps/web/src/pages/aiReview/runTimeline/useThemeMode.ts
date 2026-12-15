import { useSyncExternalStore } from 'react';
import { themeOptions } from '../../../themes/definitions';
import { DEFAULT_THEME_ID, resolveThemeId } from '../../../themes/applyTheme';

export type ThemeModeName = 'light' | 'dark';

function currentMode(): ThemeModeName {
  const id = resolveThemeId(typeof document === 'undefined' ? DEFAULT_THEME_ID : document.documentElement.dataset.theme);
  return themeOptions.find((option) => option.id === id)?.mode ?? 'dark';
}

function subscribe(notify: () => void): () => void {
  const observer = new MutationObserver(notify);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  return () => observer.disconnect();
}

/** The light or dark mode of the app's theme, following `data-theme` on <html> (set by applyTheme). */
export function useThemeMode(): ThemeModeName {
  return useSyncExternalStore(subscribe, currentMode, () => 'dark');
}
