import {
  themeIdSchema,
  tokensFor,
  type ThemeDefinition,
  type ThemeId,
  type ThemeMode,
} from '@fluid-coding/contracts';
import { WEB_PALETTES } from './palettes';
import {
  BADETITOU_DARK_TOKENS,
  BADETITOU_LIGHT_TOKENS,
  CONTRAST_DARK_TOKENS,
  CONTRAST_LIGHT_TOKENS,
  FLUID_DARK_TOKENS,
  SOLARIZED_DARK_TOKENS,
  SOLARIZED_LIGHT_TOKENS,
} from './tokens';

/** The six machine-level themes; ids are the shared contract's stable ids. */
export const themes: Record<ThemeId, ThemeDefinition> = {
  'fluid-dark': {
    id: 'fluid-dark',
    label: 'fluid dark',
    description: 'The original fluid-coding workbench palette.',
    dark: FLUID_DARK_TOKENS,
  },
  'badetitou-light': {
    id: 'badetitou-light',
    label: 'badetitou light',
    description: 'fluid default: grays, borders over shadows, green-blue-purple accents.',
    light: BADETITOU_LIGHT_TOKENS,
  },
  'badetitou-dark': {
    id: 'badetitou-dark',
    label: 'badetitou dark',
    description: 'fluid default: grays, borders over shadows, green-blue-purple accents.',
    dark: BADETITOU_DARK_TOKENS,
  },
  'solarized-light': {
    id: 'solarized-light',
    label: 'Solarized light',
    description: 'Ethan Schoonover’s low-contrast palette, warm in light mode.',
    light: SOLARIZED_LIGHT_TOKENS,
  },
  'solarized-dark': {
    id: 'solarized-dark',
    label: 'Solarized dark',
    description: 'Ethan Schoonover’s low-contrast palette, cool in dark mode.',
    dark: SOLARIZED_DARK_TOKENS,
  },
  'high-contrast': {
    id: 'high-contrast',
    label: 'High contrast',
    description: 'Black and white with strong borders, for readability.',
    light: CONTRAST_LIGHT_TOKENS,
    dark: CONTRAST_DARK_TOKENS,
  },
};

/** Default mode of each theme. High contrast follows the OS in CSS (dark first). */
export const themeModes: Record<ThemeId, ThemeMode> = {
  'fluid-dark': 'dark',
  'badetitou-light': 'light',
  'badetitou-dark': 'dark',
  'solarized-light': 'light',
  'solarized-dark': 'dark',
  'high-contrast': 'dark',
};

export const themeIds = themeIdSchema.options;

export const themeOptions = themeIds.map((id) => ({
  id,
  label: themes[id].label,
  mode: themeModes[id],
}));

/** Maps fluid tokens onto the CSS variables consumed by `styles.css`. */
export function cssVariablesFor(id: ThemeId): Record<string, string> {
  const { tokens } = tokensFor(themes[id], themeModes[id]);
  const palette = WEB_PALETTES[id];
  const [gradientStart, gradientMid, gradientEnd] = tokens.gradient ?? [
    tokens.primary,
    tokens.primary,
    tokens.primary,
  ];
  return {
    '--bg': tokens.surfaceInset ?? tokens.surface,
    '--bg-2': tokens.surface,
    '--panel': tokens.surfaceCard,
    '--panel-2': tokens.surfaceElevated,
    '--panel-3': tokens.selected,
    '--line': tokens.border,
    '--line-soft': tokens.borderSubtle,
    '--ink': tokens.ink,
    '--ink-2': tokens.inkSecondary,
    '--ink-3': tokens.inkMuted,
    '--teal': tokens.primary,
    '--teal-dim': palette.tealDim,
    '--violet': palette.violet,
    '--violet-dim': palette.violetDim,
    '--amber': palette.amber,
    '--amber-dim': palette.amberDim,
    '--red': palette.red,
    '--red-dim': palette.redDim,
    '--green': palette.green,
    '--on-accent': palette.onAccent,
    '--gradient-start': gradientStart,
    '--gradient-mid': gradientMid,
    '--gradient-end': gradientEnd,
    '--glow': palette.glow,
    '--rail-bg': palette.railBackground,
    '--topbar-bg': palette.topbarBackground,
    '--column-bg': palette.columnBackground,
    '--editor-bg': palette.editorBackground,
    '--hero-start': palette.heroStart,
  };
}
