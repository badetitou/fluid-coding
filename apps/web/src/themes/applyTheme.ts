import { themeIdSchema, type ThemeId } from '@fluid-coding/contracts';

export const DEFAULT_THEME_ID: ThemeId = 'fluid-dark';

/** Unknown or missing ids never reach the DOM: they resolve to the default theme. */
export function resolveThemeId(value: unknown): ThemeId {
  const parsed = themeIdSchema.safeParse(value);
  return parsed.success ? parsed.data : DEFAULT_THEME_ID;
}

/** Sets `data-theme` on <html> and returns the id actually applied. */
export function applyTheme(value: unknown): ThemeId {
  const id = resolveThemeId(value);
  if (typeof document !== 'undefined' && document.documentElement) {
    document.documentElement.dataset.theme = id;
  }
  return id;
}
