import { useSyncExternalStore } from 'react';
import { themeOptions } from '../../../themes/definitions';
import { DEFAULT_THEME_ID, resolveThemeId } from '../../../themes/applyTheme';

export type ThemeModeName = 'light' | 'dark';

const LIGHT_QUERY = '(prefers-color-scheme: light)';

function lightQuery(): MediaQueryList | null {
  return typeof window === 'undefined' || !window.matchMedia ? null : window.matchMedia(LIGHT_QUERY);
}

function currentMode(): ThemeModeName {
  const id = resolveThemeId(typeof document === 'undefined' ? DEFAULT_THEME_ID : document.documentElement.dataset.theme);
  // fluid's high-contrast theme ships both modes (theme.css) and follows the OS preference.
  if (id === 'high-contrast') return lightQuery()?.matches ? 'light' : 'dark';
  return themeOptions.find((option) => option.id === id)?.mode ?? 'dark';
}

function subscribe(notify: () => void): () => void {
  const observer = new MutationObserver(notify);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  const query = lightQuery();
  query?.addEventListener('change', notify);
  return () => {
    observer.disconnect();
    query?.removeEventListener('change', notify);
  };
}

/** The light or dark mode of the app's theme, following `data-theme` on <html> and the OS preference. */
export function useThemeMode(): ThemeModeName {
  return useSyncExternalStore(subscribe, currentMode, () => 'dark');
}
